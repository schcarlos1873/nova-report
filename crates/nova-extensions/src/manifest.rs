//! Manifesto `extension.json` (SRS §5.2). O JSON Schema equivalente está em
//! `extensions/schema/extension.schema.json`; esta validação é a que vale em execução.

use std::path::{Component, Path};

use base64::Engine as _;
use nova_domain::barcode::{SymbologyCategory, SymbologyDescriptor};
use serde::{Deserialize, Serialize};

use crate::diagnostics::Diagnostic;

/// Versão da ABI/API de extensões suportada por este host.
pub const EXTENSION_API: &str = "1";
/// Nome do arquivo de manifesto dentro da pasta da extensão.
pub const MANIFEST_FILE: &str = "extension.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub id: String,
    pub display_name: String,
    pub version: String,
    pub publisher: String,
    pub license: String,
    pub engines: Engines,
    pub kind: ExtensionKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub main: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub integrity: Option<String>,
    #[serde(default)]
    pub exports: Exports,
    /// Na API v1 nenhuma capacidade é concedida: a lista só pode ficar vazia.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub contributes: Contributes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engines {
    pub nova_report: String,
    pub extension_api: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtensionKind {
    WasmEncoder,
    FontEncoder,
    FontPack,
}

impl ExtensionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WasmEncoder => "wasm-encoder",
            Self::FontEncoder => "font-encoder",
            Self::FontPack => "font-pack",
        }
    }
    fn has_encoder(self) -> bool {
        !matches!(self, Self::FontPack)
    }
}

/// Nomes das funções exportadas pelo WASM (permite reaproveitar plugins Typst prontos).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exports {
    pub encode: String,
}

impl Default for Exports {
    fn default() -> Self {
        Self { encode: "encode".into() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Contributes {
    pub symbologies: Vec<SymbologyContribution>,
    pub fonts: Vec<FontContribution>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbologyContribution {
    pub id: String,
    pub label: String,
    pub category: SymbologyCategory,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<String>,
    /// Nome da simbologia no motor (ex.: `Code128` no Zint). Padrão: o próprio `id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine_symbology: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub defaults: serde_json::Map<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_xdim: Option<f64>,
    #[serde(default)]
    pub supports_circular: bool,
    #[serde(default)]
    pub supports_hrt: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<Profile>,
    /// Valor de amostra válido para a simbologia (canvas e testes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub samples: Option<String>,
    #[serde(default)]
    pub experimental: bool,
}

impl SymbologyContribution {
    pub fn engine_name(&self) -> &str {
        self.engine_symbology.as_deref().unwrap_or(&self.id)
    }

    pub fn descriptor(&self, extension: &str) -> SymbologyDescriptor {
        SymbologyDescriptor {
            extension: extension.to_string(),
            id: self.id.clone(),
            label: self.label.clone(),
            category: self.category,
            standard: self.standard.clone(),
            aliases: self.aliases.clone(),
            min_xdim: self.min_xdim,
            supports_circular: self.supports_circular,
            supports_hrt: self.supports_hrt,
            experimental: self.experimental,
            input_schema: self.input_schema.clone(),
            defaults: self.defaults.clone(),
            sample: self.samples.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub validate: Option<String>,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub base_options: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FontContribution {
    pub path: String,
    pub family: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

impl Manifest {
    /// Lê e desserializa o manifesto. O erro de JSON já sai em pt-BR, com linha e coluna.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| format!("{MANIFEST_FILE} inválido: {e}"))
    }

    /// Valida as regras que o JSON Schema não expressa sozinho. `host_version` é a
    /// versão do Nova Report em execução.
    pub fn validate(&self, host_version: &semver::Version) -> Vec<Diagnostic> {
        let mut d = Vec::new();
        let mut err = |m: String| d.push(Diagnostic::error(m));

        match self.id.split_once('.') {
            Some((publisher, name)) if is_slug(publisher) && is_slug(name) => {
                if publisher != self.publisher {
                    err(format!("`publisher` ({}) deve ser igual ao prefixo do `id` ({publisher})", self.publisher));
                }
            }
            _ => err(format!("`id` inválido: \"{}\" (esperado `publicador.nome`, só a-z, 0-9 e hífen)", self.id)),
        }
        if self.display_name.trim().is_empty() {
            err("`displayName` vazio".into());
        }
        if let Err(e) = semver::Version::parse(&self.version) {
            err(format!("`version` não é semver: \"{}\" ({e})", self.version));
        }
        if self.license.trim().is_empty() {
            err("`license` vazio: informe uma expressão SPDX".into());
        }
        if self.engines.extension_api != EXTENSION_API {
            err(format!(
                "`engines.extensionApi` = \"{}\" não é suportada (este Nova Report implementa a API {EXTENSION_API})",
                self.engines.extension_api
            ));
        }
        match semver::VersionReq::parse(&self.engines.nova_report) {
            Ok(req) if !req.matches(host_version) => err(format!(
                "incompatível: exige Nova Report {} e esta versão é {host_version}",
                self.engines.nova_report
            )),
            Ok(_) => {}
            Err(e) => err(format!("`engines.novaReport` não é uma faixa semver: \"{}\" ({e})", self.engines.nova_report)),
        }
        for c in &self.capabilities {
            err(format!("capacidade \"{c}\" não existe na API {EXTENSION_API} (extensões não têm rede, arquivos nem relógio)"));
        }

        if self.kind.has_encoder() {
            match &self.main {
                None => err(format!("`main` é obrigatório para `kind` = {}", self.kind.as_str())),
                Some(m) if !is_safe_relative(m) => err(format!("`main` deve ser um caminho relativo dentro da extensão: \"{m}\"")),
                Some(_) => {}
            }
            match &self.integrity {
                None => err("`integrity` é obrigatório quando há `main` (formato `sha256-<base64>`)".into()),
                Some(i) if crate::integrity::parse(i).is_none() => {
                    err(format!("`integrity` inválido: \"{i}\" (formato `sha256-<base64 de 32 bytes>`)"))
                }
                Some(_) => {}
            }
            if self.exports.encode.trim().is_empty() {
                err("`exports.encode` vazio".into());
            }
            if self.contributes.symbologies.is_empty() {
                err("nenhuma simbologia em `contributes.symbologies`".into());
            }
        }
        let mut seen = std::collections::HashSet::new();
        for s in &self.contributes.symbologies {
            if !is_slug(&s.id) {
                err(format!("simbologia com `id` inválido: \"{}\"", s.id));
            } else if !seen.insert(s.id.as_str()) {
                err(format!("simbologia `{}` declarada duas vezes", s.id));
            }
            if s.label.trim().is_empty() {
                err(format!("simbologia `{}` sem `label`", s.id));
            }
            if s.min_xdim.is_some_and(|x| x.is_nan() || x <= 0.0) {
                err(format!("simbologia `{}`: `minXdim` deve ser > 0", s.id));
            }
            if s.input_schema.as_ref().is_some_and(|schema| !schema.is_object()) {
                err(format!("simbologia `{}`: `inputSchema` deve ser um objeto JSON Schema", s.id));
            }
        }
        for f in &self.contributes.fonts {
            if !is_safe_relative(&f.path) {
                err(format!("fonte com caminho inválido: \"{}\"", f.path));
            }
        }
        d
    }

    /// Nome de pasta recomendado: `<id>-<versão>`.
    pub fn folder_name(&self) -> String {
        format!("{}-{}", self.id, self.version)
    }

    pub fn parsed_version(&self) -> Option<semver::Version> {
        semver::Version::parse(&self.version).ok()
    }

    pub fn symbology(&self, id: &str) -> Option<&SymbologyContribution> {
        self.contributes.symbologies.iter().find(|s| s.id == id)
    }
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Caminho relativo, sem `..`, raiz ou prefixo de unidade.
pub(crate) fn is_safe_relative(p: &str) -> bool {
    let path = Path::new(p);
    !p.is_empty()
        && !p.contains('\\')
        && path.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

/// Decodifica o base64 do `integrity` (usado pelo validador e pelo módulo de integridade).
pub(crate) fn b64(s: &str) -> Option<Vec<u8>> {
    base64::engine::general_purpose::STANDARD.decode(s).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> semver::Version {
        semver::Version::new(0, 1, 0)
    }

    fn valid() -> serde_json::Value {
        serde_json::json!({
            "id": "nova.test",
            "displayName": "Teste",
            "version": "1.0.0",
            "publisher": "nova",
            "license": "MIT",
            "engines": { "novaReport": ">=0.1.0", "extensionApi": "1" },
            "kind": "wasm-encoder",
            "main": "encoder.wasm",
            "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=",
            "contributes": { "symbologies": [ { "id": "binary", "label": "Binário", "category": "linear" } ] }
        })
    }

    fn check(v: serde_json::Value) -> Vec<String> {
        let m = Manifest::parse(v.to_string().as_bytes()).unwrap();
        m.validate(&host()).into_iter().map(|d| d.message).collect()
    }

    #[test]
    fn valid_manifest_has_no_diagnostics() {
        assert_eq!(check(valid()), Vec::<String>::new());
    }

    #[test]
    fn rejects_bad_fields() {
        let cases: &[(&str, serde_json::Value, &str)] = &[
            ("id", serde_json::json!("Nova_Test"), "`id` inválido"),
            ("publisher", serde_json::json!("outro"), "prefixo do `id`"),
            ("version", serde_json::json!("1.0"), "não é semver"),
            ("main", serde_json::json!("../fora.wasm"), "caminho relativo"),
            ("main", serde_json::json!("/abs.wasm"), "caminho relativo"),
            ("integrity", serde_json::json!("md5-abc"), "`integrity` inválido"),
            ("capabilities", serde_json::json!(["network"]), "não existe na API"),
        ];
        for (k, v, expected) in cases {
            let mut m = valid();
            m[*k] = v.clone();
            let msgs = check(m);
            assert!(msgs.iter().any(|x| x.contains(expected)), "{k}: {msgs:?}");
        }
    }

    #[test]
    fn rejects_incompatible_engine_and_api() {
        let mut m = valid();
        m["engines"] = serde_json::json!({ "novaReport": "^9.0.0", "extensionApi": "2" });
        let msgs = check(m);
        assert!(msgs.iter().any(|x| x.contains("incompatível: exige Nova Report ^9.0.0")), "{msgs:?}");
        assert!(msgs.iter().any(|x| x.contains("extensionApi")), "{msgs:?}");
    }

    #[test]
    fn rejects_duplicate_symbology_and_missing_main() {
        let mut m = valid();
        m.as_object_mut().unwrap().remove("main");
        m["contributes"]["symbologies"] = serde_json::json!([
            { "id": "a", "label": "A", "category": "linear" },
            { "id": "a", "label": "A2", "category": "matrix" }
        ]);
        let msgs = check(m);
        assert!(msgs.iter().any(|x| x.contains("`main` é obrigatório")), "{msgs:?}");
        assert!(msgs.iter().any(|x| x.contains("declarada duas vezes")), "{msgs:?}");
    }

    #[test]
    fn font_pack_needs_no_main() {
        let m = serde_json::json!({
            "id": "nova.fonts", "displayName": "Fontes", "version": "1.0.0", "publisher": "nova", "license": "OFL-1.1",
            "engines": { "novaReport": "*", "extensionApi": "1" }, "kind": "font-pack",
            "contributes": { "fonts": [ { "path": "fonts/a.ttf", "family": "A" } ] }
        });
        assert_eq!(check(m), Vec::<String>::new());
    }

    #[test]
    fn unparseable_json_reports_position() {
        let e = Manifest::parse(b"{ \"id\": ").unwrap_err();
        assert!(e.contains("extension.json inválido") && e.contains("line 1"), "{e}");
    }
}
