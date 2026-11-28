//! Descoberta, seleção de versão, carga e diagnóstico das extensões (RF-BC-EXT-01..09).
//! Implementa a porta [`BarcodeEncoder`] do domínio.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nova_domain::barcode::{BarcodePlot, EncodeError, EncodeErrorCode, EncodeRequest, SymbologyDescriptor};
use nova_domain::ports::BarcodeEncoder;
use serde::Serialize;

use crate::diagnostics::Diagnostic;
use crate::fonts::FontFile;
use crate::manifest::{FontContribution, MANIFEST_FILE, Manifest};
use crate::paths::{ExtensionSettings, Origin, SearchRoot};
use crate::sandbox::{CallOutcome, SandboxLimits, WasmEncoder};
use crate::{cbor, integrity};

/// Extensão embutida no binário (D-08): manifesto e arquivos em memória.
#[derive(Debug)]
pub struct BuiltinExtension {
    pub manifest: &'static [u8],
    pub files: &'static [(&'static str, &'static [u8])],
}

#[derive(Debug, Clone)]
enum Location {
    Dir(PathBuf),
    Builtin(&'static BuiltinExtension),
}

impl Location {
    fn read(&self, rel: &str) -> Result<Vec<u8>, String> {
        match self {
            Location::Dir(d) => std::fs::read(d.join(rel)).map_err(|e| match e.kind() {
                std::io::ErrorKind::NotFound => format!("{rel}: arquivo não encontrado em {}", d.display()),
                _ => format!("{rel}: {e}"),
            }),
            Location::Builtin(b) if rel == MANIFEST_FILE => Ok(b.manifest.to_vec()),
            Location::Builtin(b) => b
                .files
                .iter()
                .find(|(p, _)| *p == rel)
                .map(|(_, data)| data.to_vec())
                .ok_or_else(|| format!("{rel}: arquivo ausente na extensão embutida")),
        }
    }

    fn display(&self) -> String {
        match self {
            Location::Dir(d) => d.display().to_string(),
            Location::Builtin(_) => "(embutida)".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExtensionState {
    Active,
    /// Desativada pelo usuário.
    Disabled,
    /// Fora da lista de permissões da estação.
    Blocked,
    /// Manifesto, integridade ou WASM inválidos.
    Error,
    /// Outra cópia do mesmo id tem precedência.
    Shadowed,
}

/// O que o painel de Extensões e a CLI mostram (`list_extensions`, `extensions list --json`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionInfo {
    pub id: String,
    pub display_name: String,
    pub version: String,
    pub publisher: String,
    pub license: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub origin: Origin,
    pub location: String,
    pub state: ExtensionState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub integrity: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub symbologies: Vec<SymbologyDescriptor>,
    pub fonts: Vec<FontContribution>,
}

struct Entry {
    info: ExtensionInfo,
    manifest: Option<Manifest>,
    location: Location,
    encoder: Option<WasmEncoder>,
    rank: usize,
}

/// Configuração de carga. Desktop e CLI montam com [`crate::paths::search_roots`].
#[derive(Debug, Clone)]
pub struct RegistryConfig {
    pub roots: Vec<SearchRoot>,
    pub builtins: Vec<&'static BuiltinExtension>,
    pub settings: ExtensionSettings,
    pub limits: SandboxLimits,
    pub host_version: semver::Version,
}

impl RegistryConfig {
    pub fn new(roots: Vec<SearchRoot>, host_version: &str) -> Self {
        Self {
            roots,
            builtins: Vec::new(),
            settings: ExtensionSettings::default(),
            limits: SandboxLimits::default(),
            host_version: semver::Version::parse(host_version).unwrap_or_else(|_| semver::Version::new(0, 0, 0)),
        }
    }
}

pub struct ExtensionRegistry {
    entries: Vec<Entry>,
    active: HashMap<String, usize>,
    limits: SandboxLimits,
}

impl std::fmt::Debug for ExtensionRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExtensionRegistry").field("active", &self.active.keys().collect::<Vec<_>>()).finish()
    }
}

/// Resultado de `validate_extension` / `extensions validate`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub valid: bool,
    pub extension: ExtensionInfo,
}

impl ExtensionRegistry {
    /// Nunca falha: problemas viram diagnósticos na extensão correspondente.
    pub fn load(config: &RegistryConfig) -> Self {
        let mut entries = Vec::new();
        for (rank, root) in config.roots.iter().enumerate() {
            for dir in extension_dirs(&root.dir) {
                entries.push(inspect(Location::Dir(dir), root.origin, rank, &config.host_version));
            }
        }
        let rank = config.roots.len();
        for b in &config.builtins {
            entries.push(inspect(Location::Builtin(b), Origin::Builtin, rank, &config.host_version));
        }

        // precedência: pasta de busca, depois maior versão. Uma cópia com erro não esconde as outras.
        let mut order: Vec<usize> = (0..entries.len()).collect();
        order.sort_by(|&a, &b| {
            let (ea, eb) = (&entries[a], &entries[b]);
            ea.info.id.cmp(&eb.info.id).then(ea.rank.cmp(&eb.rank)).then_with(|| {
                let va = ea.manifest.as_ref().and_then(Manifest::parsed_version);
                let vb = eb.manifest.as_ref().and_then(Manifest::parsed_version);
                vb.cmp(&va)
            })
        });
        // Por id, na ordem de precedência: a primeira cópia que carrega vence. Cópias com
        // erro (manifesto, integridade, WASM) ou bloqueadas não escondem as seguintes.
        let mut chosen: HashMap<String, usize> = HashMap::new();
        for &i in &order {
            if entries[i].info.state == ExtensionState::Error {
                continue;
            }
            let id = entries[i].info.id.clone();
            if let Some(&w) = chosen.get(&id) {
                let by = format!("sobreposta por {} {}", entries[w].info.version, entries[w].location.display());
                let e = &mut entries[i];
                e.info.state = ExtensionState::Shadowed;
                e.info.diagnostics.push(Diagnostic::warning(by));
                continue;
            }
            let e = &mut entries[i];
            if config.settings.disabled.contains(&id) {
                e.info.state = ExtensionState::Disabled;
                chosen.insert(id, i);
                continue;
            }
            if let Some(allowed) = &config.settings.allowed_integrity {
                if !e.info.integrity.as_ref().is_some_and(|h| allowed.contains(h)) {
                    e.info.state = ExtensionState::Blocked;
                    e.info.diagnostics.push(Diagnostic::error(
                        "bloqueada: o `integrity` não está na lista de permissões desta estação",
                    ));
                    continue;
                }
            }
            match activate(e) {
                Ok(encoder) => {
                    e.encoder = encoder;
                    e.info.state = ExtensionState::Active;
                    chosen.insert(id, i);
                }
                Err(d) => {
                    e.info.diagnostics.push(d);
                    e.info.state = ExtensionState::Error;
                }
            }
        }
        for e in &entries {
            for d in e.info.diagnostics.iter().filter(|d| d.is_error()) {
                tracing::warn!(extension = %e.info.id, "{d}");
            }
        }
        let mut reg = Self { entries, active: HashMap::new(), limits: config.limits };
        reg.entries.sort_by(|a, b| a.info.id.cmp(&b.info.id).then(a.rank.cmp(&b.rank)));
        reg.active = reg
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.info.state == ExtensionState::Active)
            .map(|(i, e)| (e.info.id.clone(), i))
            .collect();
        reg
    }

    /// Valida uma única pasta, como faria a carga (sem configurações da estação).
    pub fn validate_dir(dir: &Path, host_version: &str) -> ValidationReport {
        let host = semver::Version::parse(host_version).unwrap_or_else(|_| semver::Version::new(0, 0, 0));
        let mut e = inspect(Location::Dir(dir.to_path_buf()), Origin::Explicit, 0, &host);
        if e.info.state != ExtensionState::Error {
            match activate(&mut e) {
                Ok(_) => e.info.state = ExtensionState::Active,
                Err(d) => {
                    e.info.diagnostics.push(d);
                    e.info.state = ExtensionState::Error;
                }
            }
        }
        ValidationReport { valid: e.info.state == ExtensionState::Active, extension: e.info }
    }

    pub fn infos(&self) -> Vec<ExtensionInfo> {
        self.entries.iter().map(|e| e.info.clone()).collect()
    }

    pub fn is_active(&self, id: &str) -> bool {
        self.active.contains_key(id)
    }

    /// Fontes contribuídas pelas extensões ativas (RF-BC-FNT-01).
    pub fn font_files(&self) -> (Vec<FontFile>, Vec<String>) {
        let mut files = Vec::new();
        let mut warnings = Vec::new();
        for &i in self.active_sorted().iter() {
            let e = &self.entries[i];
            for f in &e.info.fonts {
                match e.location.read(&f.path) {
                    Ok(data) => files.push(FontFile {
                        origin: format!("extensão {}", e.info.id),
                        name: f.path.clone(),
                        license: f.license.clone().or_else(|| Some(e.info.license.clone())),
                        data,
                    }),
                    Err(err) => warnings.push(format!("extensão {}: fonte ignorada: {err}", e.info.id)),
                }
            }
        }
        (files, warnings)
    }

    fn active_sorted(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.active.values().copied().collect();
        v.sort();
        v
    }
}

impl BarcodeEncoder for ExtensionRegistry {
    fn symbologies(&self) -> Vec<SymbologyDescriptor> {
        self.active_sorted().into_iter().flat_map(|i| self.entries[i].info.symbologies.clone()).collect()
    }

    fn encode(&self, req: &EncodeRequest) -> Result<BarcodePlot, EncodeError> {
        let unavailable = |m: String| EncodeError::new(EncodeErrorCode::ExtensionUnavailable, m);
        let entry = self.active.get(&req.extension).map(|&i| &self.entries[i]).ok_or_else(|| {
            let state = self.entries.iter().find(|e| e.info.id == req.extension).map(|e| e.info.state);
            unavailable(match state {
                None => format!("extensão `{}` não encontrada", req.extension),
                Some(s) => format!("extensão `{}` indisponível ({s:?})", req.extension),
            })
        })?;
        let manifest = entry.manifest.as_ref().expect("extensão ativa tem manifesto");
        let sym = manifest.symbology(&req.symbology).ok_or_else(|| {
            EncodeError::new(
                EncodeErrorCode::Unsupported,
                format!("a extensão `{}` não fornece a simbologia `{}`", req.extension, req.symbology),
            )
        })?;
        let encoder = entry.encoder.as_ref().ok_or_else(|| {
            EncodeError::new(EncodeErrorCode::Unsupported, format!("`{}` não tem codificador WASM", req.extension))
        })?;

        let mut opts = sym.defaults.clone();
        opts.extend(req.options.iter().map(|(k, v)| (k.clone(), v.clone())));
        opts.insert("symbology".into(), serde_json::Value::String(sym.engine_name().to_string()));
        let opts = cbor::encode(&serde_json::Value::Object(opts));

        match encoder.call(&[&opts, &req.data], self.limits)? {
            CallOutcome::Ok(bytes) => cbor::decode_plot(&bytes),
            CallOutcome::GuestError { payload, .. } => Err(cbor::decode_guest_error(&payload)),
        }
    }
}

/// Subpastas com `extension.json`, em ordem alfabética (determinismo).
fn extension_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(root) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> =
        rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.join(MANIFEST_FILE).is_file()).collect();
    dirs.sort();
    dirs
}

/// Lê e valida o manifesto, sem tocar no WASM.
fn inspect(location: Location, origin: Origin, rank: usize, host: &semver::Version) -> Entry {
    let folder = match &location {
        Location::Dir(d) => d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        Location::Builtin(_) => String::new(),
    };
    let blank = |id: String| ExtensionInfo {
        id,
        display_name: folder.clone(),
        version: String::new(),
        publisher: String::new(),
        license: String::new(),
        kind: String::new(),
        description: None,
        origin,
        location: location.display(),
        state: ExtensionState::Error,
        integrity: None,
        diagnostics: Vec::new(),
        symbologies: Vec::new(),
        fonts: Vec::new(),
    };
    let manifest = match location.read(MANIFEST_FILE).and_then(|b| Manifest::parse(&b)) {
        Ok(m) => m,
        Err(e) => {
            let mut info = blank(if folder.is_empty() { "(embutida)".into() } else { folder.clone() });
            info.diagnostics.push(Diagnostic::error(e).in_file(MANIFEST_FILE));
            return Entry { info, manifest: None, location, encoder: None, rank };
        }
    };
    let mut diagnostics: Vec<Diagnostic> =
        manifest.validate(host).into_iter().map(|d| d.in_file(MANIFEST_FILE)).collect();
    if matches!(location, Location::Dir(_)) && folder != manifest.folder_name() {
        diagnostics.push(Diagnostic::warning(format!(
            "a pasta se chama \"{folder}\"; o recomendado é \"{}\"",
            manifest.folder_name()
        )));
    }
    let failed = diagnostics.iter().any(Diagnostic::is_error);
    let info = ExtensionInfo {
        id: manifest.id.clone(),
        display_name: manifest.display_name.clone(),
        version: manifest.version.clone(),
        publisher: manifest.publisher.clone(),
        license: manifest.license.clone(),
        kind: manifest.kind.as_str().into(),
        description: manifest.description.clone(),
        origin,
        location: location.display(),
        state: if failed { ExtensionState::Error } else { ExtensionState::Active },
        integrity: manifest.integrity.clone(),
        diagnostics,
        symbologies: manifest.contributes.symbologies.iter().map(|s| s.descriptor(&manifest.id)).collect(),
        fonts: manifest.contributes.fonts.clone(),
    };
    Entry { info, manifest: Some(manifest), location, encoder: None, rank }
}

/// Confere a integridade, compila o WASM e confere as fontes declaradas.
fn activate(e: &mut Entry) -> Result<Option<WasmEncoder>, Diagnostic> {
    let manifest = e.manifest.as_ref().expect("entrada sem erro tem manifesto");
    for f in &manifest.contributes.fonts {
        if let Err(err) = e.location.read(&f.path) {
            e.info.diagnostics.push(Diagnostic::warning(format!("fonte declarada não encontrada: {err}")).in_file(&f.path));
        }
    }
    let Some(main) = &manifest.main else { return Ok(None) };
    let bytes = e.location.read(main).map_err(|err| Diagnostic::error(err).in_file(main))?;
    let declared = manifest.integrity.as_deref().unwrap_or_default();
    integrity::verify(&bytes, declared).map_err(|err| Diagnostic::error(err).in_file(main))?;
    WasmEncoder::compile(&bytes, &manifest.exports.encode)
        .map(Some)
        .map_err(|err| Diagnostic::error(err.message).in_file(main))
}
