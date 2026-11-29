//! Instalação de extensões a partir de uma pasta ou de um `.zip` (RF-BC-EXT-02, RF-BC-EXT-08).
//!
//! A extensão é validada **antes** de copiar (manifesto, integridade e WASM). Instalar uma
//! versão que já existe na pasta de destino a substitui (atualização); versões diferentes do
//! mesmo id convivem e o registro escolhe a maior.

use std::io::Read;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::manifest::MANIFEST_FILE;
use crate::registry::{ExtensionRegistry, ValidationReport};

/// Limites do `.zip` (proteção contra arquivos-bomba).
const MAX_ZIP_ENTRIES: usize = 2_000;
const MAX_ZIP_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallReport {
    /// `true` quando a extensão foi copiada para o destino.
    pub installed: bool,
    /// Pasta final da extensão (quando instalada).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// `true` quando substituiu uma instalação da mesma versão.
    pub replaced: bool,
    pub validation: ValidationReport,
}

/// Instala `source` (pasta com `extension.json` ou `.zip`) em `dest_root`.
pub fn install(source: &Path, dest_root: &Path, host_version: &str) -> Result<InstallReport, String> {
    let staging = staging_dir()?;
    let result = (|| {
        let dir = if source.is_dir() {
            source.to_path_buf()
        } else if source.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
            extract_zip(source, &staging)?;
            find_extension_dir(&staging).ok_or_else(|| format!("o .zip não contém {MANIFEST_FILE}"))?
        } else {
            return Err(format!("{}: informe uma pasta de extensão ou um arquivo .zip", source.display()));
        };

        let validation = ExtensionRegistry::validate_dir(&dir, host_version);
        if !validation.valid {
            return Ok(InstallReport { installed: false, path: None, replaced: false, validation });
        }
        let folder = format!("{}-{}", validation.extension.id, validation.extension.version);
        let dest = dest_root.join(&folder);
        if dir.canonicalize().ok() == dest.canonicalize().ok() {
            return Err("a extensão já está nesta pasta de destino".into());
        }
        let replaced = dest.exists();
        std::fs::create_dir_all(dest_root).map_err(|e| format!("{}: {e}", dest_root.display()))?;
        // copia para uma pasta temporária ao lado e troca no fim: uma falha no meio não
        // deixa uma extensão pela metade no lugar da anterior
        let tmp = dest_root.join(format!(".{folder}.instalando"));
        let _ = std::fs::remove_dir_all(&tmp);
        copy_dir(&dir, &tmp)?;
        if replaced {
            std::fs::remove_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        }
        std::fs::rename(&tmp, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let mut validation = validation;
        validation.extension.location = dest.display().to_string();
        Ok(InstallReport { installed: true, path: Some(dest.display().to_string()), replaced, validation })
    })();
    let _ = std::fs::remove_dir_all(&staging);
    result
}

fn staging_dir() -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let d = std::env::temp_dir().join(format!("novareport-ext-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
    std::fs::create_dir_all(&d).map_err(|e| format!("{}: {e}", d.display()))?;
    Ok(d)
}

/// Extrai com caminhos confinados ao destino (`enclosed_name`: recusa `..` e absolutos).
fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: .zip inválido ({e})", zip_path.display()))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(format!(".zip com arquivos demais ({} > {MAX_ZIP_ENTRIES})", archive.len()));
    }
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| format!(".zip: {e}"))?;
        let Some(rel) = entry.enclosed_name() else {
            return Err(format!(".zip com caminho inseguro: {}", entry.name().map(|n| n.into_owned()).unwrap_or_default()));
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut buf = Vec::new();
        // lê no máximo o que cabe no limite restante (o tamanho declarado pode mentir)
        let remaining = MAX_ZIP_BYTES.saturating_sub(total);
        (&mut entry).take(remaining + 1).read_to_end(&mut buf).map_err(|e| format!(".zip: {e}"))?;
        total += buf.len() as u64;
        if total > MAX_ZIP_BYTES {
            return Err(format!(".zip excede {} MB descompactado", MAX_ZIP_BYTES / 1024 / 1024));
        }
        std::fs::write(&out, buf).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    Ok(())
}

/// `extension.json` na raiz do `.zip` ou dentro de uma única pasta.
fn find_extension_dir(root: &Path) -> Option<PathBuf> {
    if root.join(MANIFEST_FILE).is_file() {
        return Some(root.to_path_buf());
    }
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p.join(MANIFEST_FILE).is_file())
        .collect();
    dirs.sort();
    (dirs.len() == 1).then(|| dirs.remove(0))
}

/// Cópia recursiva; links simbólicos são ignorados (a extensão não pode apontar para fora).
fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        let target = to.join(entry.file_name());
        if ty.is_symlink() {
            continue;
        } else if ty.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target).map_err(|e| format!("{}: {e}", target.display()))?;
        }
    }
    Ok(())
}
