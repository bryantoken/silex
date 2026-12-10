//! Miniaturas da Galeria: reduz a imagem para no máximo 360 px e guarda em JPEG
//! no cache do app. A chave junta caminho, tamanho e data de modificação, então
//! editar a imagem gera uma miniatura nova. Abrir fotos de vários MB inteiras na
//! grade travava a rolagem; a miniatura tem poucos KB.

use crate::{ensure_inside, err, vault_root, Res, VaultState};
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tauri::{AppHandle, Manager, State};

const SIZE: u32 = 360;
/// Imagens pequenas já são leves: usa o próprio arquivo
const SKIP_BELOW: u64 = 150 * 1024;

fn cache_dir(app: &AppHandle) -> Res<PathBuf> {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    if let Some(d) = DIR.get() {
        return Ok(d.clone());
    }
    let dir = app.path().app_cache_dir().map_err(err)?.join("thumbs");
    fs::create_dir_all(&dir).map_err(err)?;
    app.asset_protocol_scope().allow_directory(&dir, false).map_err(err)?;
    Ok(DIR.get_or_init(|| dir).clone())
}

fn decodable(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp")
}

fn render(src: &Path, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut dec = ImageReader::open(src)?.with_guessed_format()?.into_decoder()?;
    let orientation = dec.orientation()?;
    let mut img = DynamicImage::from_decoder(dec)?;
    img.apply_orientation(orientation);
    let small = img.thumbnail(SIZE, SIZE).to_rgb8();
    // Grava num temporário e renomeia: duas chamadas ao mesmo tempo não deixam arquivo pela metade
    let tmp = out.with_extension("tmp");
    small.save_with_format(&tmp, ImageFormat::Jpeg)?;
    fs::rename(&tmp, out)?;
    Ok(())
}

/// Caminho da miniatura de `path` (ou o próprio arquivo, se não vale/não dá para reduzir).
#[tauri::command(async)]
pub fn thumbnail(path: String, app: AppHandle, state: State<VaultState>) -> Res<String> {
    let root = vault_root(&state)?;
    let src = ensure_inside(&root, Path::new(&path))?;
    let meta = fs::metadata(&src).map_err(err)?;
    if meta.len() < SKIP_BELOW || !decodable(&src) {
        return Ok(path);
    }
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let key = Sha256::digest(format!("{}|{}|{}", src.display(), meta.len(), modified).as_bytes());
    let name: String = key.iter().take(12).map(|b| format!("{b:02x}")).collect();
    let out = cache_dir(&app)?.join(format!("{name}.jpg"));
    if !out.exists() && render(&src, &out).is_err() {
        return Ok(path);
    }
    Ok(out.to_string_lossy().to_string())
}
