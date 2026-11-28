//! Registro: precedência, versões, integridade, estados e diagnósticos (RF-BC-EXT-01..07).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use nova_domain::barcode::{EncodeErrorCode, EncodeRequest};
use nova_domain::ports::BarcodeEncoder;
use nova_extensions::{
    BuiltinExtension, ExtensionInfo, ExtensionRegistry, ExtensionSettings, ExtensionState, Origin, RegistryConfig,
    SearchRoot, integrity,
};

const HOST: &str = "0.1.0";

struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("nr-reg-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn wasm() -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../extensions/nova.test-binary-1.0.0/encoder.wasm"))
        .unwrap()
}

/// Cria `<root>/<pasta>` com a extensão de teste, permitindo alterar o manifesto.
fn install(root: &Path, version: &str, edit: impl FnOnce(&mut serde_json::Value)) -> PathBuf {
    let wasm = wasm();
    let mut m = serde_json::json!({
        "id": "nova.test-binary", "displayName": "Teste", "version": version, "publisher": "nova", "license": "MIT",
        "engines": { "novaReport": ">=0.1.0", "extensionApi": "1" }, "kind": "wasm-encoder",
        "main": "encoder.wasm", "integrity": integrity::compute(&wasm),
        "contributes": { "symbologies": [ { "id": "binary", "label": "Binário", "category": "linear" } ] }
    });
    edit(&mut m);
    let dir = root.join(format!("{}-{}", m["id"].as_str().unwrap(), version));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("extension.json"), serde_json::to_vec_pretty(&m).unwrap()).unwrap();
    std::fs::write(dir.join("encoder.wasm"), wasm).unwrap();
    dir
}

fn load(roots: Vec<SearchRoot>, settings: ExtensionSettings) -> ExtensionRegistry {
    let mut cfg = RegistryConfig::new(roots, HOST);
    cfg.settings = settings;
    ExtensionRegistry::load(&cfg)
}

fn root(dir: &Path, origin: Origin) -> SearchRoot {
    SearchRoot { dir: dir.to_path_buf(), origin }
}

fn by_version<'a>(infos: &'a [ExtensionInfo], v: &str) -> &'a ExtensionInfo {
    infos.iter().find(|i| i.version == v).unwrap()
}

fn req() -> EncodeRequest {
    EncodeRequest { extension: "nova.test-binary".into(), symbology: "binary".into(), data: b"A".to_vec(), options: Default::default() }
}

#[test]
fn highest_version_wins_inside_a_root() {
    let t = Tmp::new();
    install(&t.0, "1.0.0", |_| {});
    install(&t.0, "1.2.0", |_| {});
    let reg = load(vec![root(&t.0, Origin::User)], Default::default());
    let infos = reg.infos();
    assert_eq!(by_version(&infos, "1.2.0").state, ExtensionState::Active);
    let old = by_version(&infos, "1.0.0");
    assert_eq!(old.state, ExtensionState::Shadowed);
    assert!(old.diagnostics[0].message.contains("sobreposta por 1.2.0"));
}

#[test]
fn project_root_beats_user_root_even_with_lower_version() {
    let (p, u) = (Tmp::new(), Tmp::new());
    install(&p.0, "1.0.0", |_| {});
    install(&u.0, "2.0.0", |_| {});
    let reg = load(vec![root(&p.0, Origin::Project), root(&u.0, Origin::User)], Default::default());
    let infos = reg.infos();
    assert_eq!(by_version(&infos, "1.0.0").state, ExtensionState::Active);
    assert_eq!(by_version(&infos, "1.0.0").origin, Origin::Project);
    assert_eq!(by_version(&infos, "2.0.0").state, ExtensionState::Shadowed);
}

#[test]
fn broken_copy_does_not_hide_a_good_one() {
    let (p, u) = (Tmp::new(), Tmp::new());
    install(&p.0, "3.0.0", |m| m["integrity"] = integrity::compute(b"outro").into());
    install(&u.0, "1.0.0", |_| {});
    let reg = load(vec![root(&p.0, Origin::Project), root(&u.0, Origin::User)], Default::default());
    let infos = reg.infos();
    let broken = by_version(&infos, "3.0.0");
    assert_eq!(broken.state, ExtensionState::Error);
    assert!(broken.diagnostics.iter().any(|d| d.message.contains("não confere")), "{:?}", broken.diagnostics);
    assert_eq!(broken.diagnostics.last().unwrap().file.as_deref(), Some("encoder.wasm"));
    assert_eq!(by_version(&infos, "1.0.0").state, ExtensionState::Active);
    assert!(reg.encode(&req()).is_ok());
}

#[test]
fn integrity_mismatch_disables_and_encode_reports_unavailable() {
    let t = Tmp::new();
    let dir = install(&t.0, "1.0.0", |_| {});
    std::fs::write(dir.join("encoder.wasm"), b"\0asm\x01\0\0\0").unwrap(); // trocado depois de publicado
    let reg = load(vec![root(&t.0, Origin::Project)], Default::default());
    assert_eq!(reg.infos()[0].state, ExtensionState::Error);
    let e = reg.encode(&req()).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::ExtensionUnavailable);
    assert!(e.message.contains("Error"), "{e}");
}

#[test]
fn incompatible_version_and_bad_json_become_diagnostics() {
    let t = Tmp::new();
    install(&t.0, "1.0.0", |m| m["engines"]["novaReport"] = "^9".into());
    let bad = t.0.join("quebrada-0.0.1");
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("extension.json"), "{ \"id\": ").unwrap();
    std::fs::create_dir_all(t.0.join("sem-manifesto")).unwrap(); // ignorada em silêncio

    let infos = load(vec![root(&t.0, Origin::Project)], Default::default()).infos();
    assert_eq!(infos.len(), 2, "{infos:?}");
    assert!(infos.iter().all(|i| i.state == ExtensionState::Error));
    let incompatible = infos.iter().find(|i| i.id == "nova.test-binary").unwrap();
    assert!(incompatible.diagnostics.iter().any(|d| d.message.contains("incompatível")));
    let broken = infos.iter().find(|i| i.id == "quebrada-0.0.1").unwrap();
    assert_eq!(broken.diagnostics[0].file.as_deref(), Some("extension.json"));
}

#[test]
fn disabled_and_blocked_states() {
    let t = Tmp::new();
    install(&t.0, "1.0.0", |_| {});
    let roots = || vec![root(&t.0, Origin::User)];

    let mut s = ExtensionSettings::default();
    s.set_enabled("nova.test-binary", false);
    let reg = load(roots(), s.clone());
    assert_eq!(reg.infos()[0].state, ExtensionState::Disabled);
    assert!(reg.symbologies().is_empty());
    assert_eq!(reg.encode(&req()).unwrap_err().code, EncodeErrorCode::ExtensionUnavailable);

    s.set_enabled("nova.test-binary", true);
    s.allowed_integrity = Some(["sha256-outra".to_string()].into());
    assert_eq!(load(roots(), s.clone()).infos()[0].state, ExtensionState::Blocked);

    s.allowed_integrity = Some([integrity::compute(&wasm())].into());
    assert_eq!(load(roots(), s).infos()[0].state, ExtensionState::Active);
}

#[test]
fn folder_name_mismatch_is_only_a_warning() {
    let t = Tmp::new();
    let dir = install(&t.0, "1.0.0", |_| {});
    std::fs::rename(&dir, t.0.join("minha-copia")).unwrap();
    let info = &load(vec![root(&t.0, Origin::Project)], Default::default()).infos()[0];
    assert_eq!(info.state, ExtensionState::Active);
    assert!(info.diagnostics[0].message.contains("nova.test-binary-1.0.0"));
}

#[test]
fn declared_font_missing_is_a_warning_and_font_files_are_exposed() {
    let t = Tmp::new();
    let dir = install(&t.0, "1.0.0", |m| {
        m["contributes"]["fonts"] = serde_json::json!([
            { "path": "fonts/Teste.ttf", "family": "Teste", "license": "OFL-1.1" },
            { "path": "fonts/Falta.ttf", "family": "Falta" }
        ])
    });
    std::fs::create_dir_all(dir.join("fonts")).unwrap();
    std::fs::write(dir.join("fonts/Teste.ttf"), b"fonte").unwrap();
    let reg = load(vec![root(&t.0, Origin::Project)], Default::default());
    let info = &reg.infos()[0];
    assert_eq!(info.state, ExtensionState::Active);
    assert!(info.diagnostics.iter().any(|d| d.message.contains("não encontrada")));
    let (files, warnings) = reg.font_files();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].origin, "extensão nova.test-binary");
    assert_eq!(files[0].license.as_deref(), Some("OFL-1.1"));
    assert_eq!(warnings.len(), 1);
}

static TEST_WASM: std::sync::LazyLock<&'static [u8]> = std::sync::LazyLock::new(|| Box::leak(wasm().into_boxed_slice()));
static TEST_MANIFEST: std::sync::LazyLock<&'static [u8]> = std::sync::LazyLock::new(|| {
    let m = serde_json::json!({
        "id": "nova.embutida", "displayName": "Embutida", "version": "1.0.0", "publisher": "nova", "license": "MIT",
        "engines": { "novaReport": "*", "extensionApi": "1" }, "kind": "wasm-encoder",
        "main": "encoder.wasm", "integrity": integrity::compute(&TEST_WASM),
        "contributes": { "symbologies": [ { "id": "binary", "label": "Binário", "category": "linear" } ] }
    });
    Box::leak(serde_json::to_vec(&m).unwrap().into_boxed_slice())
});

#[test]
fn builtin_extension_loads_last_and_can_be_overridden() {
    let files: &'static [(&'static str, &'static [u8])] = Box::leak(Box::new([("encoder.wasm", *TEST_WASM)]));
    let builtin: &'static BuiltinExtension = Box::leak(Box::new(BuiltinExtension { manifest: &TEST_MANIFEST, files }));
    let t = Tmp::new();
    let mut cfg = RegistryConfig::new(vec![root(&t.0, Origin::User)], HOST);
    cfg.builtins = vec![builtin];
    let reg = ExtensionRegistry::load(&cfg);
    let info = &reg.infos()[0];
    assert_eq!((info.id.as_str(), info.state, info.origin), ("nova.embutida", ExtensionState::Active, Origin::Builtin));
    assert_eq!(info.location, "(embutida)");

    // uma cópia em pasta de usuário tem precedência sobre a embutida
    install(&t.0, "0.5.0", |m| m["id"] = "nova.embutida".into());
    let reg = ExtensionRegistry::load(&cfg);
    let infos = reg.infos();
    assert_eq!(by_version(&infos, "0.5.0").state, ExtensionState::Active);
    assert_eq!(by_version(&infos, "1.0.0").state, ExtensionState::Shadowed);
}

#[test]
fn listing_is_deterministic_and_serializable() {
    let t = Tmp::new();
    install(&t.0, "1.0.0", |_| {});
    install(&t.0, "1.1.0", |_| {});
    let a = serde_json::to_string(&load(vec![root(&t.0, Origin::User)], Default::default()).infos()).unwrap();
    let b = serde_json::to_string(&load(vec![root(&t.0, Origin::User)], Default::default()).infos()).unwrap();
    assert_eq!(a, b);
    assert!(a.contains("\"state\":\"active\"") && a.contains("\"state\":\"shadowed\"") && a.contains("\"origin\":\"user\""));
}
