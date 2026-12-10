//! Comandos dos plugins nativos (reescritas em Rust dos plugins do Obsidian):
//! Templater, Numerals, Exportar e Mesa, além das chaves
//! de API e de arquivos genéricos usados por Canvas e Excalidraw.

use crate::config::{self, VaultConfig};
use crate::pages;
use crate::{app_dir, collect_markdown, ensure_inside, err, is_md, reindex_note, validate_name, vault_root, Res, VaultState};
use crate::{export, mesa, net, secrets, templater};
use serde_json::{json, Map, Value};
use std::fs;
use std::path::Path;
use tauri::{AppHandle, State};

/// Plugins nativos ativos por padrão (os que dependem de chave ficam desligados).
const DEFAULT_CORE: &[&str] = &["rustview", "excel-paste", "templater", "numerals", "export", "canvas", "excalidraw", "chat"];

pub fn enabled_core(cfg: &VaultConfig) -> Vec<String> {
    cfg.core_plugins.clone().unwrap_or_else(|| DEFAULT_CORE.iter().map(|s| s.to_string()).collect())
}

pub fn core_enabled(cfg: &VaultConfig, id: &str) -> bool {
    enabled_core(cfg).iter().any(|x| x == id)
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).to_string_lossy().replace('\\', "/")
}

fn mtime_ms(p: &Path) -> i64 {
    fs::metadata(p).ok().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis()).unwrap_or(0)
}

fn ctime_ms(p: &Path) -> i64 {
    fs::metadata(p).ok().and_then(|m| m.created().ok()).map(|t| chrono::DateTime::<chrono::Utc>::from(t).timestamp_millis()).unwrap_or_else(|| mtime_ms(p))
}

// ---------- Chaves ----------

#[tauri::command(async)]
pub fn secret_len(name: String) -> usize {
    secrets::len(&name)
}

#[tauri::command(async)]
pub fn set_secret(name: String, value: String) -> Res<usize> {
    secrets::set(&name, &value)?;
    Ok(secrets::len(&name))
}

#[tauri::command(async)]
pub async fn jev_test(model: String) -> Res<f64> {
    let a = net::jev_ask(&model, &json!("ok"), &json!({ "ok": { "type": "noul", "instructions": "Is this text the word ok?" } }), 20, 1).await?;
    a.answers.pointer("/ok/noul").and_then(Value::as_f64).ok_or_else(|| "Jev respondeu sem o valor esperado.".into())
}

#[tauri::command(async)]
pub async fn llm_test(provider: String, model: String) -> Res<bool> {
    let r = net::llm_call(&provider, &model, "Responda JSON {\"ok\":true}.", &json!({})).await?;
    Ok(r.value.get("ok") == Some(&json!(true)))
}

// ---------- Templater ----------

#[tauri::command(async)]
pub fn templater_list(state: State<VaultState>) -> Res<Vec<Value>> {
    let root = vault_root(&state)?;
    let s: templater::Settings = config::load_vault(&root).plugin("templater");
    let Some(dir) = templater::templates_dir(&root, &s) else { return Ok(Vec::new()) };
    let mut out: Vec<Value> = collect_markdown(&dir)
        .into_iter()
        .map(|p| json!({ "path": p.to_string_lossy(), "name": p.file_stem().unwrap().to_string_lossy(), "folder": rel_of(&root, p.parent().unwrap()) }))
        .collect();
    out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    Ok(out)
}

#[tauri::command(async)]
pub fn templater_render(template: String, target: String, answers: Vec<String>, clipboard: String, state: State<VaultState>) -> Res<Value> {
    let root = vault_root(&state)?;
    let tpl = ensure_inside(&root, Path::new(&template))?;
    let target = ensure_inside(&root, Path::new(&target))?;
    let src = fs::read_to_string(&tpl).map_err(err)?;
    let existing = fs::read_to_string(&target).unwrap_or_default();
    let page = pages::parse_page(&target, &root, &existing);
    let to_local = |ms: i64| chrono::DateTime::from_timestamp_millis(ms).map(|t| t.with_timezone(&chrono::Local).naive_local()).unwrap_or_else(|| chrono::Local::now().naive_local());
    let now = chrono::Utc::now().timestamp_millis();
    let ctx = templater::FileCtx {
        root: &root,
        target: &target,
        frontmatter: page.frontmatter.clone(),
        tags: page.tags.clone(),
        created: to_local(if target.exists() { ctime_ms(&target) } else { now }),
        modified: to_local(if target.exists() { mtime_ms(&target) } else { now }),
        clipboard,
        answers,
    };
    let (text, prompts) = templater::render(&src, &ctx)?;
    // Posição do cursor em unidades UTF-16 (o editor conta assim)
    let cursor = text.find(templater::CURSOR).map(|b| text[..b].encode_utf16().count());
    Ok(json!({ "text": text.replace(templater::CURSOR, ""), "prompts": prompts, "cursor": cursor }))
}

/// Template de pasta configurado para uma nova nota (se o gatilho estiver ligado).
#[tauri::command(async)]
pub fn templater_for_folder(target: String, state: State<VaultState>) -> Res<Option<String>> {
    let root = vault_root(&state)?;
    let cfg = config::load_vault(&root);
    if !core_enabled(&cfg, "templater") {
        return Ok(None);
    }
    let s: templater::Settings = cfg.plugin("templater");
    if !s.trigger_on_file_creation {
        return Ok(None);
    }
    let rel = rel_of(&root, Path::new(&target));
    let folder = rel.rsplit_once('/').map(|(f, _)| f).unwrap_or("");
    Ok(templater::folder_template(&s, folder).map(|t| {
        let t = if t.ends_with(".md") { t } else { format!("{t}.md") };
        root.join(t).to_string_lossy().to_string()
    }).filter(|p| Path::new(p).is_file()))
}

// ---------- Exportar ----------

// Comandos assíncronos: a conversão roda fora da thread principal. Comandos
// síncronos do Tauri rodam nela e congelavam a janela (e o cursor do mouse)
// enquanto o HTML/DOCX era montado.

#[tauri::command(async)]
pub async fn export_html(path: String, state: State<'_, VaultState>) -> Res<String> {
    let root = vault_root(&state)?;
    let note = ensure_inside(&root, Path::new(&path))?;
    tauri::async_runtime::spawn_blocking(move || export::to_html(&root, &note)).await.map_err(err)?
}

/// Grava a exportação em `folder/name.format`. Sem `overwrite`, um arquivo já
/// existente devolve o erro "EXISTE" (o painel pergunta antes de substituir).
#[tauri::command(async)]
pub async fn export_write(
    path: String,
    format: String,
    folder: String,
    name: String,
    overwrite: bool,
    // HTML já renderizado pelo app (igual à leitura: LaTeX, Mermaid, callouts...)
    html: Option<String>,
    state: State<'_, VaultState>,
) -> Res<String> {
    let root = vault_root(&state)?;
    let note = ensure_inside(&root, Path::new(&path))?;
    let dir = Path::new(&folder);
    if !dir.is_dir() {
        return Err("A pasta de destino não existe.".into());
    }
    let stem = validate_name(name.trim().trim_end_matches(&format!(".{format}")))?;
    let out = dir.join(format!("{stem}.{format}"));
    if out.exists() && !overwrite {
        return Err("EXISTE".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        match format.as_str() {
            "html" => match html {
                Some(h) => fs::write(&out, h).map_err(err),
                None => fs::write(&out, export::to_html(&root, &note)?).map_err(err),
            },
            "docx" => export::to_docx(&root, &note, &out),
            "epub" | "odt" | "rtf" | "tex" | "pptx" => export::with_pandoc(&root, &note, &out),
            _ => Err("Formato inválido.".into()),
        }?;
        Ok(out.to_string_lossy().to_string())
    })
    .await
    .map_err(err)?
}

#[tauri::command(async)]
pub fn export_pandoc() -> Option<String> {
    export::pandoc_version()
}

// ---------- Mesa ----------

fn mesa_settings(root: &Path) -> mesa::Settings {
    config::load_vault(root).plugin("mesa")
}

fn store_for<'a>(root: &'a Path, s: &mesa::Settings) -> Res<mesa::Store<'a>> {
    Ok(mesa::Store { vault: root, root: mesa::safe_path(&s.root)? })
}

fn reindex_rel(state: &State<VaultState>, root: &Path, rel: &str) {
    let p = root.join(rel);
    if is_md(&p) {
        if let Ok(c) = fs::read_to_string(&p) {
            let _ = reindex_note(state, root, &p, &c);
        }
    }
}

#[tauri::command(async)]
pub fn mesa_init(state: State<VaultState>) -> Res<mesa::Settings> {
    let root = vault_root(&state)?;
    let s = mesa_settings(&root);
    let store = store_for(&root, &s)?;
    store.init()?;
    if mesa::config_note_read(&root, &s.root).is_none() {
        mesa::config_note_write(&root, &s)?;
    }
    Ok(s)
}

#[tauri::command(async)]
pub fn mesa_save_settings(settings: mesa::Settings, state: State<VaultState>) -> Res<()> {
    let root = vault_root(&state)?;
    let mut cfg = config::load_vault(&root);
    cfg.plugin_settings.insert("mesa".into(), serde_json::to_value(&settings).map_err(err)?);
    config::save_vault(&root, &cfg)?;
    mesa::config_note_write(&root, &settings)
}

#[tauri::command(async)]
pub fn mesa_all(state: State<VaultState>) -> Res<Vec<mesa::Record>> {
    let root = vault_root(&state)?;
    Ok(store_for(&root, &mesa_settings(&root))?.all(None))
}

#[tauri::command(async)]
pub fn mesa_create(kind: String, title: String, extra: Map<String, Value>, body: String, state: State<VaultState>) -> Res<mesa::Record> {
    let root = vault_root(&state)?;
    let r = store_for(&root, &mesa_settings(&root))?.create(&kind, &title, &extra, &body)?;
    reindex_rel(&state, &root, &r.path);
    Ok(r)
}

#[tauri::command(async)]
pub fn mesa_update(path: String, base: String, patch: Map<String, Value>, body: Option<String>, state: State<VaultState>) -> Res<mesa::Record> {
    let root = vault_root(&state)?;
    let r = store_for(&root, &mesa_settings(&root))?.update(&path, &base, &patch, body.as_deref())?;
    reindex_rel(&state, &root, &r.path);
    Ok(r)
}

#[tauri::command(async)]
pub fn mesa_undo(file: String, state: State<VaultState>) -> Res<()> {
    let root = vault_root(&state)?;
    store_for(&root, &mesa_settings(&root))?.undo(&file)
}

#[tauri::command(async)]
pub fn mesa_history(limit: usize, state: State<VaultState>) -> Res<Value> {
    let root = vault_root(&state)?;
    let (rows, total) = store_for(&root, &mesa_settings(&root))?.history(limit);
    Ok(json!({ "rows": rows, "total": total }))
}

#[tauri::command(async)]
pub fn mesa_usage(state: State<VaultState>) -> Res<Vec<Value>> {
    let root = vault_root(&state)?;
    Ok(mesa::usage_load(&store_for(&root, &mesa_settings(&root))?))
}

#[tauri::command(async)]
pub fn mesa_context(projects: Vec<Value>, focus: Option<Vec<String>>, budget: usize, state: State<VaultState>) -> Res<Map<String, Value>> {
    let root = vault_root(&state)?;
    let s = mesa_settings(&root);
    mesa::context(&store_for(&root, &s)?, &s, &projects, focus.as_deref(), budget)
}

#[tauri::command(async)]
pub async fn mesa_ai(app: AppHandle, system: String, input: Value, purpose: String, task: Option<String>, tasks: Vec<Value>, state: State<'_, VaultState>) -> Res<Value> {
    let root = vault_root(&state)?;
    let s = mesa_settings(&root);
    let store = store_for(&root, &s)?;
    mesa::ai_call(&store, &app_dir(&app)?, &s, &system, &input, &purpose, task.as_deref(), &tasks).await
}

#[tauri::command(async)]
pub async fn mesa_jev(app: AppHandle, state_json: Value, questions: Value, purpose: String, tasks: Vec<Value>, state: State<'_, VaultState>) -> Res<Value> {
    let root = vault_root(&state)?;
    let s = mesa_settings(&root);
    let store = store_for(&root, &s)?;
    mesa::jev_call(&store, &app_dir(&app)?, &s, &state_json, &questions, &purpose, &tasks).await
}

#[tauri::command(async)]
pub fn mesa_local_get(app: AppHandle, state: State<VaultState>) -> Res<Map<String, Value>> {
    Ok(mesa::local_get(&app_dir(&app)?, &vault_root(&state)?))
}

#[tauri::command(async)]
pub fn mesa_local_set(app: AppHandle, key: String, value: Value, state: State<VaultState>) -> Res<()> {
    mesa::local_set(&app_dir(&app)?, &vault_root(&state)?, &key, value)
}

#[tauri::command(async)]
pub fn mesa_read(path: String, state: State<VaultState>) -> Res<String> {
    let root = vault_root(&state)?;
    store_for(&root, &mesa_settings(&root))?.read(&path)
}

// ---------- Arquivos genéricos (Canvas, Excalidraw) ----------

const TEXT_EXTS: &[&str] = &["canvas", "excalidraw", "md", "json"];

/// Grava um arquivo de texto do cofre (canvas, desenhos). Notas usam save_note.
#[tauri::command(async)]
pub fn write_text_file(path: String, content: String, state: State<VaultState>) -> Res<()> {
    let root = vault_root(&state)?;
    let p = ensure_inside(&root, Path::new(&path))?;
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    if !TEXT_EXTS.contains(&ext.as_str()) {
        return Err("Tipo de arquivo não permitido.".into());
    }
    fs::write(&p, &content).map_err(err)?;
    if is_md(&p) {
        reindex_note(&state, &root, &p, &content)?;
    }
    Ok(())
}

/// Cria um arquivo novo (nome único) numa pasta do cofre e devolve o caminho.
#[tauri::command(async)]
pub fn create_file(folder: String, name: String, ext: String, content: String, state: State<VaultState>) -> Res<String> {
    let root = vault_root(&state)?;
    let dir = Path::new(&folder).canonicalize().map_err(err)?;
    if !dir.starts_with(&root) {
        return Err("Pasta fora do cofre.".into());
    }
    if !TEXT_EXTS.contains(&ext.rsplit('.').next().unwrap_or("")) {
        return Err("Tipo de arquivo não permitido.".into());
    }
    fs::create_dir_all(&dir).map_err(err)?;
    let base = validate_name(&name)?;
    let mut p = dir.join(format!("{base}.{ext}"));
    let mut n = 1;
    while p.exists() {
        p = dir.join(format!("{base} {n}.{ext}"));
        n += 1;
    }
    fs::write(&p, &content).map_err(err)?;
    if is_md(&p) {
        reindex_note(&state, &root, &p, &content)?;
    }
    Ok(p.to_string_lossy().to_string())
}
