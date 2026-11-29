//! Paridade desktop/CLI (RNF-BC-CMP-02): a CLI lista exatamente o que a composição
//! compartilhada (`nova_extensions::load_environment`, usada também pelo desktop) carrega.

use std::path::PathBuf;
use std::process::Command;

use nova_extensions::EnvironmentOptions;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

fn cli(args: &[&str]) -> std::process::Output {
    let home = std::env::temp_dir().join(format!("nr-cli-home-{}", std::process::id()));
    Command::new(env!("CARGO_BIN_EXE_nova-report"))
        .args(args)
        .current_dir(std::env::temp_dir())
        .env("NOVA_REPORT_HOME", home)
        .output()
        .unwrap()
}

#[test]
fn list_json_matches_shared_composition() {
    let dir = repo().join("extensions");
    let out = cli(&["extensions", "list", "--json", "--no-user-extensions", "--extensions-dir", dir.to_str().unwrap()]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let from_cli: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();

    let opts = EnvironmentOptions {
        explicit_dirs: vec![dir],
        project_dir: Some(std::env::temp_dir()),
        include_user: false,
    };
    let env = nova_extensions::load_environment(&opts, env!("CARGO_PKG_VERSION"));
    let in_process = serde_json::to_value(env.registry.infos()).unwrap();
    assert_eq!(from_cli, in_process);
    let by_id = |id: &str| from_cli.as_array().unwrap().iter().find(|e| e["id"] == id).cloned().unwrap();
    assert_eq!(by_id("nova.test-binary")["state"], "active");
    assert_eq!(by_id("nova.barcode-zint")["state"], "active");
    assert_eq!(by_id("nova.barcode-zint")["origin"], "builtin");
}

#[test]
fn validate_exit_codes() {
    let ok = cli(&["extensions", "validate", repo().join("extensions/nova.test-binary-1.0.0").to_str().unwrap(), "--json"]);
    assert_eq!(ok.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&ok.stdout).unwrap();
    assert_eq!(report["valid"], true);

    let bad = cli(&["extensions", "validate", repo().join("crates").to_str().unwrap()]);
    assert_eq!(bad.status.code(), Some(3));
    assert!(String::from_utf8_lossy(&bad.stdout).contains("extension.json: arquivo não encontrado"));

    assert_eq!(cli(&["extensions"]).status.code(), Some(1));
}

#[test]
fn install_into_user_home() {
    let home = std::env::temp_dir().join(format!("nr-cli-install-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_nova-report"))
        .args(["extensions", "install", repo().join("extensions/nova.test-binary-1.0.0").to_str().unwrap()])
        .env("NOVA_REPORT_HOME", &home)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(home.join("extensions/nova.test-binary-1.0.0/encoder.wasm").is_file());
    // e passa a ser listada como extensão do usuário
    let list = Command::new(env!("CARGO_BIN_EXE_nova-report"))
        .args(["extensions", "list", "--json"])
        .current_dir(std::env::temp_dir())
        .env("NOVA_REPORT_HOME", &home)
        .output()
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    assert!(v.as_array().unwrap().iter().any(|e| e["id"] == "nova.test-binary" && e["origin"] == "user"));
    std::fs::remove_dir_all(home).ok();
}
