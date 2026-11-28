//! Extensão de teste `extensions/nova.test-binary-1.0.0`: reprodutibilidade e caminho completo.

use std::path::PathBuf;

use nova_domain::barcode::{EncodeErrorCode, EncodeRequest};
use nova_domain::ports::BarcodeEncoder;
use nova_extensions::{ExtensionRegistry, ExtensionState, Origin, RegistryConfig, SearchRoot, integrity};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ext_dir() -> PathBuf {
    repo().join("extensions/nova.test-binary-1.0.0")
}

/// `encoder.wasm` é gerado de `encoder.wat`, e o `integrity` do manifesto confere.
/// Com `NOVA_REGEN_TEST_EXTENSION=1`, regenera os dois.
#[test]
fn wasm_and_integrity_match_the_wat_source() {
    let dir = ext_dir();
    let wasm = wat::parse_file(dir.join("encoder.wat")).expect("encoder.wat compila");
    let manifest_path = dir.join("extension.json");
    let manifest = std::fs::read_to_string(&manifest_path).unwrap();
    let mut json: serde_json::Value = serde_json::from_str(&manifest).unwrap();
    let expected = integrity::compute(&wasm);

    if std::env::var_os("NOVA_REGEN_TEST_EXTENSION").is_some() {
        std::fs::write(dir.join("encoder.wasm"), &wasm).unwrap();
        let old = json["integrity"].as_str().unwrap().to_string();
        std::fs::write(&manifest_path, manifest.replace(&old, &expected)).unwrap();
        json["integrity"] = expected.clone().into();
    }
    let on_disk = std::fs::read(dir.join("encoder.wasm")).expect("encoder.wasm presente (regenere com NOVA_REGEN_TEST_EXTENSION=1)");
    assert!(on_disk == wasm, "encoder.wasm desatualizado em relação a encoder.wat");
    assert_eq!(json["integrity"], expected, "integrity do manifesto desatualizado");
}

fn registry() -> ExtensionRegistry {
    let cfg = RegistryConfig::new(
        vec![SearchRoot { dir: repo().join("extensions"), origin: Origin::Project }],
        env!("CARGO_PKG_VERSION"),
    );
    ExtensionRegistry::load(&cfg)
}

fn req(data: &str) -> EncodeRequest {
    EncodeRequest {
        extension: "nova.test-binary".into(),
        symbology: "binary".into(),
        data: data.as_bytes().to_vec(),
        options: Default::default(),
    }
}

#[test]
fn repo_test_extension_is_active_and_encodes() {
    let reg = registry();
    let info = reg.infos().into_iter().find(|i| i.id == "nova.test-binary").expect("extensão de teste descoberta");
    assert_eq!(info.state, ExtensionState::Active, "{:?}", info.diagnostics);
    assert!(info.diagnostics.is_empty(), "{:?}", info.diagnostics);
    assert_eq!(reg.symbologies().len(), 1);

    // 'A' = 0x41 = 0100_0001 → barras nos módulos 1 e 7
    let plot = reg.encode(&req("A")).unwrap();
    assert_eq!((plot.width, plot.height), (8.0, 10.0));
    let xs: Vec<f64> = plot.rectangles.iter().map(|r| r.x).collect();
    assert_eq!(xs, vec![1.0, 7.0]);
    assert!(plot.rectangles.iter().all(|r| r.width == 1.0 && r.height == 10.0 && r.ink.as_deref() == Some("foreground")));

    // 32 bytes de 0xFF → 256 barras (cabeçalho de array de 2 bytes)
    let plot = reg.encode(&req(&"\u{7f}".repeat(32))).unwrap();
    assert_eq!(plot.rectangles.len(), 32 * 7);
    assert_eq!(reg.encode(&req("")).unwrap().rectangles.len(), 0);
}

#[test]
fn samples_declared_by_the_extension_hold() {
    let reg = registry();
    let valid: serde_json::Value =
        serde_json::from_slice(&std::fs::read(ext_dir().join("samples/valid.json")).unwrap()).unwrap();
    for s in valid.as_array().unwrap() {
        let plot = reg.encode(&req(s["data"].as_str().unwrap())).unwrap();
        assert_eq!(plot.width, s["expect"]["width"].as_f64().unwrap());
        let xs: Vec<f64> = plot.rectangles.iter().map(|r| r.x).collect();
        let want: Vec<f64> = s["expect"]["barsAt"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        assert_eq!(xs, want);
    }
    let invalid: serde_json::Value =
        serde_json::from_slice(&std::fs::read(ext_dir().join("samples/invalid.json")).unwrap()).unwrap();
    for s in invalid.as_array().unwrap() {
        let e = reg.encode(&req(s["data"].as_str().unwrap())).unwrap_err();
        assert_eq!(e.code.as_str(), s["expectError"].as_str().unwrap());
        assert!(e.message.contains("32 bytes"), "{e}");
    }
}

#[test]
fn unknown_symbology_and_extension_are_structured_errors() {
    let reg = registry();
    let mut r = req("A");
    r.symbology = "qrcode".into();
    assert_eq!(reg.encode(&r).unwrap_err().code, EncodeErrorCode::Unsupported);
    r.extension = "nova.barcode-zint".into();
    assert_eq!(reg.encode(&r).unwrap_err().code, EncodeErrorCode::ExtensionUnavailable);
}

#[test]
fn validate_dir_accepts_the_test_extension() {
    let report = ExtensionRegistry::validate_dir(&ext_dir(), env!("CARGO_PKG_VERSION"));
    assert!(report.valid, "{:?}", report.extension.diagnostics);
}

/// O schema publicado é JSON válido e cobre o manifesto de exemplo (checagem leve, sem
/// validador de JSON Schema como dependência: campos obrigatórios e enums).
#[test]
fn published_schema_matches_the_example_manifest() {
    let schema: serde_json::Value =
        serde_json::from_slice(&std::fs::read(repo().join("extensions/schema/extension.schema.json")).unwrap()).unwrap();
    let manifest: serde_json::Value = serde_json::from_slice(&std::fs::read(ext_dir().join("extension.json")).unwrap()).unwrap();
    for key in schema["required"].as_array().unwrap() {
        assert!(manifest.get(key.as_str().unwrap()).is_some(), "falta {key}");
    }
    for key in manifest.as_object().unwrap().keys() {
        assert!(schema["properties"].get(key).is_some(), "campo {key} fora do schema");
    }
    let kinds = schema["properties"]["kind"]["enum"].as_array().unwrap();
    assert!(kinds.contains(&manifest["kind"]));
    let cats = schema["$defs"]["symbology"]["properties"]["category"]["enum"].as_array().unwrap();
    for s in manifest["contributes"]["symbologies"].as_array().unwrap() {
        assert!(cats.contains(&s["category"]));
        for k in s.as_object().unwrap().keys() {
            assert!(schema["$defs"]["symbology"]["properties"].get(k).is_some(), "simbologia: campo {k} fora do schema");
        }
    }
    // o padrão de integrity do schema aceita o valor calculado
    let integrity = manifest["integrity"].as_str().unwrap();
    assert!(integrity.starts_with("sha256-") && integrity.len() == 7 + 44, "{integrity}");
}
