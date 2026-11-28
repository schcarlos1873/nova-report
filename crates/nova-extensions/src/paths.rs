//! Locais de busca e configurações compartilhadas por desktop e CLI (paridade, RNF-BC-CMP-02).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Variável que redefine a pasta de dados do usuário (testes, CI, instalações portáteis).
pub const HOME_ENV: &str = "NOVA_REPORT_HOME";
const SETTINGS_FILE: &str = "extensions-settings.json";

/// `<dados do usuário>/NovaReport` (ou `$NOVA_REPORT_HOME`).
pub fn user_home() -> Option<PathBuf> {
    match std::env::var_os(HOME_ENV) {
        Some(p) if !p.is_empty() => Some(PathBuf::from(p)),
        _ => dirs::data_dir().map(|d| d.join("NovaReport")),
    }
}

pub fn user_extensions_dir() -> Option<PathBuf> {
    user_home().map(|h| h.join("extensions"))
}

pub fn user_fonts_dir() -> Option<PathBuf> {
    user_home().map(|h| h.join("fonts"))
}

pub fn settings_path() -> Option<PathBuf> {
    user_home().map(|h| h.join(SETTINGS_FILE))
}

/// De onde veio uma extensão ou fonte. A ordem das variantes é a precedência.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// `--extensions-dir` da CLI.
    Explicit,
    /// `<pasta do .nrep>/extensions` ou `/fonts`.
    Project,
    /// `<dados do usuário>/NovaReport/...`.
    User,
    /// Embutida no binário.
    Builtin,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Explicit => "linha de comando",
            Origin::Project => "projeto",
            Origin::User => "usuário",
            Origin::Builtin => "embutida",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchRoot {
    pub dir: PathBuf,
    pub origin: Origin,
}

/// Pastas de busca na ordem do SRS (RF-BC-EXT-01): linha de comando → projeto → usuário.
/// As embutidas entram por último, pelo registro. `leaf` é `"extensions"` ou `"fonts"`.
pub fn search_roots(leaf: &str, explicit: &[PathBuf], project_dir: Option<&Path>, include_user: bool) -> Vec<SearchRoot> {
    let mut roots: Vec<SearchRoot> =
        explicit.iter().map(|d| SearchRoot { dir: d.clone(), origin: Origin::Explicit }).collect();
    if let Some(p) = project_dir {
        roots.push(SearchRoot { dir: p.join(leaf), origin: Origin::Project });
    }
    if include_user {
        if let Some(h) = user_home() {
            roots.push(SearchRoot { dir: h.join(leaf), origin: Origin::User });
        }
    }
    // mesma pasta por dois caminhos (ex.: projeto dentro da pasta do usuário): vale a primeira
    let mut seen = BTreeSet::new();
    roots.retain(|r| seen.insert(std::fs::canonicalize(&r.dir).unwrap_or_else(|_| r.dir.clone())));
    roots
}

/// Estado por estação, fora do `.nrep` (RF-BC-EXT-03, D-10).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ExtensionSettings {
    /// Ids desativados pelo usuário.
    pub disabled: BTreeSet<String>,
    /// Lista de permissões por `integrity`. `None` = sem restrição.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub allowed_integrity: Option<BTreeSet<String>>,
}

impl ExtensionSettings {
    /// Lê o arquivo; ausente ou ilegível = padrão (o erro volta como aviso).
    pub fn load(path: &Path) -> (Self, Option<String>) {
        match std::fs::read(path) {
            Ok(b) => match serde_json::from_slice(&b) {
                Ok(s) => (s, None),
                Err(e) => (Self::default(), Some(format!("{}: configuração ignorada ({e})", path.display()))),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Self::default(), None),
            Err(e) => (Self::default(), Some(format!("{}: {e}", path.display()))),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_vec_pretty(self).expect("configuração serializável");
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json)?;
        std::fs::rename(tmp, path)
    }

    pub fn set_enabled(&mut self, id: &str, enabled: bool) {
        if enabled {
            self.disabled.remove(id);
        } else {
            self.disabled.insert(id.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roots_follow_precedence_and_dedupe() {
        let tmp = std::env::temp_dir().join(format!("nr-roots-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join("extensions")).unwrap();
        let roots = search_roots("extensions", &[tmp.join("extensions")], Some(&tmp), false);
        assert_eq!(roots.len(), 1, "a pasta do projeto é a mesma da explícita: {roots:?}");
        assert_eq!(roots[0].origin, Origin::Explicit);
        let roots = search_roots("fonts", &[], Some(&tmp), false);
        assert_eq!(roots, vec![SearchRoot { dir: tmp.join("fonts"), origin: Origin::Project }]);
        std::fs::remove_dir_all(tmp).ok();
    }

    #[test]
    fn settings_round_trip() {
        let path = std::env::temp_dir().join(format!("nr-settings-{}/s.json", std::process::id()));
        let mut s = ExtensionSettings::default();
        s.set_enabled("acme.postal", false);
        s.save(&path).unwrap();
        let (loaded, warn) = ExtensionSettings::load(&path);
        assert_eq!((loaded, warn), (s.clone(), None));
        std::fs::write(&path, "{ruim").unwrap();
        let (loaded, warn) = ExtensionSettings::load(&path);
        assert_eq!(loaded, ExtensionSettings::default());
        assert!(warn.unwrap().contains("ignorada"));
        std::fs::remove_dir_all(path.parent().unwrap()).ok();
    }
}
