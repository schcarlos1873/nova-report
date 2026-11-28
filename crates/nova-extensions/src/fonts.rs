//! Fontes de `fonts/` (projeto e usuário) e das extensões (RF-BC-FNT-01..04).
//!
//! Este módulo só descobre e lê arquivos. O registro no Typst (deduplicação,
//! famílias, embutir no PDF) fica no `FontLibrary` da engine.

use std::path::{Path, PathBuf};

use crate::paths::SearchRoot;

const FONT_EXT: [&str; 4] = ["ttf", "otf", "ttc", "otc"];
const MAX_DEPTH: usize = 4;

/// Arquivo de fonte já lido, com a origem para o seletor e para os diagnósticos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontFile {
    /// Ex.: `"projeto"`, `"usuário"`, `"extensão nova.barcode-fonts"`.
    pub origin: String,
    /// Caminho (ou caminho relativo dentro da extensão) para mensagens.
    pub name: String,
    /// Arquivo de licença encontrado ou licença declarada no manifesto.
    pub license: Option<String>,
    pub data: Vec<u8>,
}

/// Lê as fontes das pastas `fonts/`. Devolve os arquivos e os avisos.
pub fn discover(roots: &[SearchRoot]) -> (Vec<FontFile>, Vec<String>) {
    let mut files = Vec::new();
    let mut warnings = Vec::new();
    for root in roots {
        let mut paths = Vec::new();
        collect(&root.dir, 0, &mut paths);
        paths.sort();
        for p in paths {
            match std::fs::read(&p) {
                Ok(data) => {
                    let license = license_near(&p, &root.dir);
                    if license.is_none() {
                        warnings.push(format!("{}: licença não informada (coloque um LICENSE ao lado da fonte)", p.display()));
                    }
                    files.push(FontFile { origin: root.origin.label().into(), name: p.display().to_string(), license, data });
                }
                Err(e) => warnings.push(format!("{}: {e}", p.display())),
            }
        }
    }
    (files, warnings)
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.filter_map(Result::ok) {
        let p = e.path();
        if p.is_dir() {
            if depth < MAX_DEPTH {
                collect(&p, depth + 1, out);
            }
        } else if p
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| FONT_EXT.contains(&x.to_ascii_lowercase().as_str()))
        {
            out.push(p);
        }
    }
}

/// `LICENSE*`, `OFL*` ou `COPYING*` na pasta da fonte ou em uma pasta acima, até a raiz.
fn license_near(font: &Path, root: &Path) -> Option<String> {
    let mut dir = font.parent();
    while let Some(d) = dir {
        if let Ok(rd) = std::fs::read_dir(d) {
            let mut names: Vec<String> = rd.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
            names.sort();
            if let Some(n) = names.into_iter().find(|n| {
                let u = n.to_ascii_uppercase();
                u.starts_with("LICENSE") || u.starts_with("OFL") || u.starts_with("COPYING")
            }) {
                return Some(n);
            }
        }
        if d == root {
            break;
        }
        dir = d.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::Origin;

    #[test]
    fn finds_nested_fonts_and_flags_missing_license() {
        let root = std::env::temp_dir().join(format!("nr-fonts-{}", std::process::id()));
        std::fs::create_dir_all(root.join("ocr-b")).unwrap();
        std::fs::create_dir_all(root.join("sem-licenca")).unwrap();
        std::fs::write(root.join("ocr-b/OCRB.otf"), b"x").unwrap();
        std::fs::write(root.join("ocr-b/OFL.txt"), b"ofl").unwrap();
        std::fs::write(root.join("sem-licenca/A.TTF"), b"y").unwrap();
        std::fs::write(root.join("leia.txt"), b"z").unwrap();

        let (files, warnings) = discover(&[SearchRoot { dir: root.clone(), origin: Origin::Project }]);
        assert_eq!(files.len(), 2, "{files:?}");
        assert_eq!(files[0].license.as_deref(), Some("OFL.txt"));
        assert_eq!(files[0].origin, "projeto");
        assert_eq!(files[1].license, None);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("licença não informada"));
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_root_is_silent() {
        let (files, warnings) =
            discover(&[SearchRoot { dir: PathBuf::from("/nao/existe/fonts"), origin: Origin::User }]);
        assert!(files.is_empty() && warnings.is_empty());
    }
}
