//! # nova-extensions
//!
//! Adaptador de infraestrutura das extensões plug-and-play do Nova Report
//! (`docs/barcode/SRS.md` §3.6, §3.7 e §5):
//!
//! * [`paths`]: pastas de busca (linha de comando → projeto → usuário → embutidas) e
//!   configurações por estação (ativar/desativar, lista de permissões);
//! * [`manifest`]: `extension.json` e suas regras de validação;
//! * [`integrity`]: `sha256-<base64>` conferido antes de carregar;
//! * [`sandbox`]: execução WASM com `wasmi` 1.1, limites de combustível e memória;
//! * [`registry`]: seleção de versões, diagnósticos e a porta
//!   [`BarcodeEncoder`](nova_domain::ports::BarcodeEncoder);
//! * [`fonts`]: descoberta de fontes em `fonts/`.
//!
//! Uma extensão com defeito vira diagnóstico, nunca pânico (RF-BC-EXT-07).

use std::path::PathBuf;

pub mod cbor;
pub mod diagnostics;
pub mod fonts;
pub mod install;
pub mod integrity;
pub mod manifest;
pub mod paths;
pub mod registry;
pub mod sandbox;

pub use diagnostics::{Diagnostic, Severity};
pub use fonts::FontFile;
pub use manifest::{EXTENSION_API, ExtensionKind, Manifest};
pub use paths::{ExtensionSettings, Origin, SearchRoot};
pub use registry::{BuiltinExtension, ExtensionInfo, ExtensionRegistry, ExtensionState, RegistryConfig, ValidationReport};
pub use sandbox::{SandboxLimits, WasmEncoder};

/// Zint 2.16.0 compilado em `tools/zint-wasm` (D-08, D-16). ~700 KB no binário.
pub static ZINT: BuiltinExtension = BuiltinExtension {
    manifest: include_bytes!("../builtin/nova.barcode-zint/extension.json"),
    files: &[
        ("encoder.wasm", include_bytes!("../builtin/nova.barcode-zint/encoder.wasm")),
        ("LICENSE", include_bytes!("../builtin/nova.barcode-zint/LICENSE")),
    ],
};

/// Id da extensão embutida de barcodes.
pub const ZINT_ID: &str = "nova.barcode-zint";

/// Extensões embutidas no binário (carregadas por último na ordem de precedência).
pub fn builtin_extensions() -> Vec<&'static BuiltinExtension> {
    vec![&ZINT]
}

/// O que desktop e CLI precisam saber para montar o ambiente de extensões.
#[derive(Debug, Clone, Default)]
pub struct EnvironmentOptions {
    /// `--extensions-dir` (CLI). Maior precedência.
    pub explicit_dirs: Vec<PathBuf>,
    /// Pasta do `.nrep`: contribui `extensions/` e `fonts/` do projeto.
    pub project_dir: Option<PathBuf>,
    /// Incluir `<dados do usuário>/NovaReport/{extensions,fonts}` e as configurações da estação.
    pub include_user: bool,
}

/// Extensões carregadas e fontes a registrar, com os avisos da carga.
pub struct Environment {
    pub registry: ExtensionRegistry,
    /// `fonts/` do projeto, `fonts/` do usuário e fontes das extensões ativas, nessa ordem.
    pub fonts: Vec<FontFile>,
    pub warnings: Vec<String>,
}

/// Único ponto de composição usado pelo desktop e pela CLI (paridade, RNF-BC-CMP-02).
pub fn load_environment(opts: &EnvironmentOptions, host_version: &str) -> Environment {
    let mut warnings = Vec::new();
    let roots = paths::search_roots("extensions", &opts.explicit_dirs, opts.project_dir.as_deref(), opts.include_user);
    let mut config = RegistryConfig::new(roots, host_version);
    config.builtins = builtin_extensions();
    if opts.include_user {
        if let Some(p) = paths::settings_path() {
            let (settings, warn) = ExtensionSettings::load(&p);
            config.settings = settings;
            warnings.extend(warn);
        }
    }
    let registry = ExtensionRegistry::load(&config);

    let font_roots = paths::search_roots("fonts", &[], opts.project_dir.as_deref(), opts.include_user);
    let (mut fonts, font_warnings) = fonts::discover(&font_roots);
    warnings.extend(font_warnings);
    let (ext_fonts, ext_warnings) = registry.font_files();
    fonts.extend(ext_fonts);
    warnings.extend(ext_warnings);
    Environment { registry, fonts, warnings }
}

/// Registro compartilhado e recarregável (desktop): os serviços guardam um `Arc` deste
/// valor e enxergam a troca feita por `reload_extensions` sem serem recriados.
#[derive(Debug)]
pub struct SharedRegistry(std::sync::RwLock<std::sync::Arc<ExtensionRegistry>>);

impl SharedRegistry {
    pub fn new(registry: ExtensionRegistry) -> Self {
        Self(std::sync::RwLock::new(std::sync::Arc::new(registry)))
    }

    pub fn current(&self) -> std::sync::Arc<ExtensionRegistry> {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn replace(&self, registry: ExtensionRegistry) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = std::sync::Arc::new(registry);
    }
}

impl nova_domain::ports::BarcodeEncoder for SharedRegistry {
    fn symbologies(&self) -> Vec<nova_domain::barcode::SymbologyDescriptor> {
        self.current().symbologies()
    }

    fn encode(
        &self,
        request: &nova_domain::barcode::EncodeRequest,
    ) -> Result<nova_domain::barcode::BarcodePlot, nova_domain::barcode::EncodeError> {
        self.current().encode(request)
    }
}
