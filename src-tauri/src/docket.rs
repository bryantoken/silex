//! Docket: liga pastas do cofre a projetos do Docket (gestão de demandas do time).
//!
//! Cada conexão tem uma chave que vale para um único projeto (dk_<prefixo>_<segredo>).
//! A chave fica no Cofre de Credenciais do sistema (`docket-<prefixo>`), nunca no config.json.
//! A sincronização manda, das pastas escolhidas e das notas que elas citam por [[link]]
//! (um nível), o caminho, as propriedades, tags, títulos, links e o texto; o Docket guarda o
//! texto cifrado e só o abre quando a IA precisa. Só o que mudou desde a última vez é enviado.

use crate::{collect_markdown, config, pages, secrets, vault_root, Res, VaultState};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;
use std::time::Duration;
use tauri::State;

/// Limites do servidor (o Docket recusa acima disso).
const MAX_ARQUIVO: usize = 1_000_000;
const LOTE_ARQUIVOS: usize = 100;
const LOTE_BYTES: usize = 4_000_000;

static CHAVE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^dk_([0-9a-f]{12})_[A-Za-z0-9_-]{20,64}$").unwrap());

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("Silex-Docket/0.1")
        .timeout(Duration::from_secs(60))
        .build()
        .expect("cliente HTTP")
});

#[derive(Deserialize, Serialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Conexao {
    pub prefixo: String,
    pub projeto: String,
    pub pastas: Vec<String>,
}

#[derive(Deserialize, Default, Debug)]
#[serde(default)]
struct Settings {
    url: String,
    conexoes: Vec<Conexao>,
}

fn nome_segredo(prefixo: &str) -> String {
    format!("docket-{prefixo}")
}

fn base(url: &str) -> Res<String> {
    let u = url.trim().trim_end_matches('/');
    if !(u.starts_with("https://") || u.starts_with("http://localhost") || u.starts_with("http://127.0.0.1")) {
        return Err("Endereço do Docket inválido: use https:// (ou http://localhost para testes).".into());
    }
    Ok(u.to_string())
}

async fn api(url: &str, chave: &str, rota: &str, corpo: Option<Value>) -> Res<Value> {
    let alvo = format!("{}/api/vault{rota}", base(url)?);
    let req = match corpo {
        Some(c) => CLIENT.post(&alvo).json(&c),
        None => CLIENT.get(&alvo),
    };
    let res = req.bearer_auth(chave).send().await.map_err(|e| {
        if e.is_timeout() { "Docket: tempo limite.".to_string() } else if e.is_connect() { "Docket fora do ar ou endereço errado.".to_string() } else { format!("Docket: {e}") }
    })?;
    let status = res.status().as_u16();
    let v: Value = res.json().await.unwrap_or(Value::Null);
    if status == 401 {
        return Err("O Docket recusou a chave (inválida ou revogada).".into());
    }
    if status >= 400 {
        let msg = v.get("erro").and_then(Value::as_str).unwrap_or("erro");
        return Err(format!("Docket respondeu {status}: {msg}"));
    }
    Ok(v)
}

fn dispositivo() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).map(|h| format!("Silex em {h}")).unwrap_or_else(|_| "Silex".into())
}

/// Confere a chave no Docket e guarda no cofre de credenciais. Devolve o projeto.
#[tauri::command(async)]
pub async fn docket_conectar(url: String, chave: String) -> Res<Value> {
    let chave = chave.trim().to_string();
    let caps = CHAVE_RE.captures(&chave).ok_or("Chave em formato inválido (esperado dk_…).")?;
    let prefixo = caps[1].to_string();
    let info = api(&url, &chave, "", None).await?;
    secrets::set(&nome_segredo(&prefixo), &chave)?;
    Ok(json!({ "prefixo": prefixo, "projeto": info.get("projeto").cloned().unwrap_or(Value::Null) }))
}

/// Remove a chave do cofre de credenciais (a conexão no Docket continua até ser revogada lá).
#[tauri::command]
pub fn docket_esquecer(prefixo: String) -> Res<()> {
    secrets::set(&nome_segredo(&prefixo), "")
}

/// Quais conexões têm chave salva neste computador.
#[tauri::command]
pub fn docket_chaves(prefixos: Vec<String>) -> Vec<bool> {
    prefixos.iter().map(|p| secrets::len(&nome_segredo(p)) > 0).collect()
}

/// Sincroniza todas as conexões configuradas no cofre aberto.
#[tauri::command(async)]
pub async fn docket_sincronizar(state: State<'_, VaultState>) -> Res<Vec<Value>> {
    let root = vault_root(&state)?;
    let cfg: Settings = config::load_vault(&root).plugin("docket");
    if cfg.url.trim().is_empty() || cfg.conexoes.is_empty() {
        return Ok(Vec::new());
    }
    let mut saida = Vec::new();
    for c in &cfg.conexoes {
        let r = match secrets::get(&nome_segredo(&c.prefixo)) {
            None => Err("Sem chave neste computador: conecte de novo.".to_string()),
            Some(chave) => sincronizar_uma(&root, &cfg.url, &chave, &c.pastas).await,
        };
        saida.push(match r {
            Ok(v) => json!({ "prefixo": c.prefixo, "projeto": c.projeto, "ok": true, "resultado": v }),
            Err(e) => json!({ "prefixo": c.prefixo, "projeto": c.projeto, "ok": false, "erro": e }),
        });
    }
    Ok(saida)
}

struct Arquivo {
    caminho: String,
    texto: String,
    hash: String,
    modificado: String,
    fora: bool,
}

fn relativo(root: &Path, p: &Path) -> Option<String> {
    let r = p.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
    // Nada de pastas ocultas (.silex, .obsidian, .git…).
    if r.split('/').any(|s| s.starts_with('.')) { None } else { Some(r) }
}

fn ler(root: &Path, caminho: &str, fora: bool) -> Option<Arquivo> {
    let p = root.join(caminho);
    let texto = fs::read_to_string(&p).ok()?;
    if texto.len() > MAX_ARQUIVO {
        return None;
    }
    let modificado: DateTime<Utc> = fs::metadata(&p).and_then(|m| m.modified()).map(DateTime::<Utc>::from).unwrap_or_else(|_| Utc::now());
    Some(Arquivo {
        caminho: caminho.to_string(),
        hash: hex(&Sha256::digest(texto.as_bytes())),
        texto,
        modificado: modificado.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        fora,
    })
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn dentro(caminho: &str, pastas: &[String]) -> bool {
    pastas.iter().any(|p| {
        let p = p.trim().trim_matches('/');
        !p.is_empty() && (caminho == p || caminho.starts_with(&format!("{p}/")))
    })
}

fn resolver(alvo: &str, caminhos: &HashSet<String>, por_nome: &HashMap<String, String>) -> Option<String> {
    let a = alvo.replace('\\', "/");
    let a = a.trim_start_matches("./");
    let com_md = if a.to_lowercase().ends_with(".md") { a.to_string() } else { format!("{a}.md") };
    if caminhos.contains(&com_md) {
        return Some(com_md);
    }
    let nome = com_md.rsplit('/').next()?.to_lowercase();
    por_nome.get(&nome).cloned()
}

/// Título: propriedade title/titulo; senão o primeiro "# "; senão o nome do arquivo.
fn titulo(page: &pages::Page) -> String {
    for k in ["title", "titulo"] {
        if let Some(t) = page.frontmatter.get(k).and_then(Value::as_str) {
            return t.to_string();
        }
    }
    page.headings.iter().find(|h| h.level == 1).map(|h| h.text.clone()).unwrap_or_else(|| page.name.clone())
}

async fn sincronizar_uma(root: &Path, url: &str, chave: &str, pastas: &[String]) -> Res<Value> {
    if pastas.iter().all(|p| p.trim().is_empty()) {
        return Err("Escolha ao menos uma pasta para esta conexão.".into());
    }
    let todos: Vec<String> = collect_markdown(root).iter().filter_map(|p| relativo(root, p)).collect();
    let caminhos: HashSet<String> = todos.iter().cloned().collect();
    let mut por_nome: HashMap<String, String> = HashMap::new();
    for c in &todos {
        if let Some(n) = c.rsplit('/').next() {
            por_nome.entry(n.to_lowercase()).or_insert_with(|| c.clone());
        }
    }

    // A pasta, e um nível de notas citadas fora dela (ex.: atas de reunião).
    let mut arquivos: Vec<Arquivo> = todos.iter().filter(|c| dentro(c, pastas)).filter_map(|c| ler(root, c, false)).collect();
    let na_pasta = arquivos.len();
    let mut vistos: HashSet<String> = arquivos.iter().map(|a| a.caminho.clone()).collect();
    let mut citadas = Vec::new();
    for a in &arquivos {
        let page = pages::parse_page(&root.join(&a.caminho), root, &a.texto);
        for alvo in &page.links {
            if let Some(c) = resolver(alvo, &caminhos, &por_nome) {
                if vistos.insert(c.clone()) {
                    if let Some(x) = ler(root, &c, true) {
                        citadas.push(x);
                    }
                }
            }
        }
    }
    arquivos.extend(citadas);

    let manifesto = api(
        url,
        chave,
        "/manifesto",
        Some(json!({
            "dispositivo": dispositivo(),
            "pastas": pastas,
            "arquivos": arquivos.iter().map(|a| json!({ "caminho": a.caminho, "hash": a.hash })).collect::<Vec<_>>(),
        })),
    )
    .await?;
    let enviar: HashSet<String> = manifesto["enviar"].as_array().into_iter().flatten().filter_map(|v| v.as_str().map(String::from)).collect();
    let removidos = manifesto["removidos"].as_u64().unwrap_or(0);

    let fila: Vec<&Arquivo> = arquivos.iter().filter(|a| enviar.contains(&a.caminho)).collect();
    let mut lote: Vec<Value> = Vec::new();
    let mut bytes = 0usize;
    for a in &fila {
        let page = pages::parse_page(&root.join(&a.caminho), root, &a.texto);
        let item = json!({
            "caminho": a.caminho,
            "hash": a.hash,
            "modificadoEm": a.modificado,
            "titulo": titulo(&page),
            "propriedades": page.frontmatter,
            "tags": page.tags,
            "titulos": page.headings.iter().map(|h| h.text.clone()).collect::<Vec<_>>(),
            "links": page.links,
            "foraDaPasta": a.fora,
            "conteudo": a.texto,
        });
        if !lote.is_empty() && (lote.len() >= LOTE_ARQUIVOS || bytes + a.texto.len() > LOTE_BYTES) {
            api(url, chave, "/arquivos", Some(json!({ "arquivos": std::mem::take(&mut lote) }))).await?;
            bytes = 0;
        }
        bytes += a.texto.len();
        lote.push(item);
    }
    if !lote.is_empty() {
        api(url, chave, "/arquivos", Some(json!({ "arquivos": lote }))).await?;
    }
    let fim = api(url, chave, "/concluir", Some(json!({ "enviados": fila.len(), "removidos": removidos }))).await?;
    Ok(json!({
        "na_pasta": na_pasta,
        "citadas": arquivos.len() - na_pasta,
        "enviados": fila.len(),
        "removidos": removidos,
        "total": fim.get("arquivos").cloned().unwrap_or(Value::Null),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pastas_e_links() {
        let pastas = vec!["projects/prisma".to_string()];
        assert!(dentro("projects/prisma/a.md", &pastas));
        assert!(!dentro("projects/prisma2/a.md", &pastas));
        let caminhos: HashSet<String> = ["meetings/ata.md".to_string(), "projects/p/dec.md".to_string()].into();
        let por_nome: HashMap<String, String> = [("ata.md".to_string(), "meetings/ata.md".to_string())].into();
        assert_eq!(resolver("ata", &caminhos, &por_nome).as_deref(), Some("meetings/ata.md"));
        assert_eq!(resolver("projects/p/dec", &caminhos, &por_nome).as_deref(), Some("projects/p/dec.md"));
        assert_eq!(resolver("nada", &caminhos, &por_nome), None);
    }

    #[test]
    fn chave_e_endereco() {
        assert!(CHAVE_RE.is_match("dk_f18391477595_WsS4kNT51Vjy521karyeHlAwaRg0O8Rj"));
        assert!(!CHAVE_RE.is_match("dk_xyz_abc"));
        assert!(base("http://example.com").is_err());
        assert_eq!(base("https://docket.empresa.com/").unwrap(), "https://docket.empresa.com");
    }

    #[test]
    fn hash_igual_ao_do_servidor() {
        // sha-256 do texto em UTF-8, em hexadecimal minúsculo (o Docket confere o mesmo).
        assert_eq!(hex(&Sha256::digest("oi".as_bytes())), "87f633634cc4b02f628685651f0a29b7bfa22a0bd841f725c6772dd00a58d489");
    }
}
