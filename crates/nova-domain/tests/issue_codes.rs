//! Todo código de problema emitido pelo backend tem tradução `issue.<código>` nos três
//! dicionários da interface (apps/desktop/src/i18n). Evita mensagem sem tradução ao
//! acrescentar uma regra nova de validação.

use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Códigos literais passados a `error_c`/`warn_c`, a `structural_issues_coded` e a `code: Some(...)`.
fn emitted_codes() -> BTreeSet<String> {
    let files = [
        "crates/nova-domain/src/report/validation.rs",
        "crates/nova-domain/src/report/barcode.rs",
        "crates/nova-application/src/use_cases/documents.rs",
    ];
    let mut codes = BTreeSet::new();
    for f in files {
        let src = std::fs::read_to_string(root().join(f)).unwrap();
        for marker in ["error_c(\"", "warn_c(\"", "(true, \"", "(false, \"", "code: Some(\""] {
            for part in src.split(marker).skip(1) {
                let code = part.split('"').next().unwrap();
                if !code.is_empty() && code.chars().all(|c| c.is_ascii_alphanumeric()) {
                    codes.insert(code.to_string());
                }
            }
        }
    }
    codes
}

#[test]
fn every_issue_code_is_translated_in_all_locales() {
    let codes = emitted_codes();
    assert!(codes.len() >= 60, "códigos encontrados: {}", codes.len());
    for locale in ["pt-BR", "en-US", "es-ES"] {
        let dict = std::fs::read_to_string(root().join(format!("apps/desktop/src/i18n/{locale}.ts"))).unwrap();
        let missing: Vec<&String> = codes.iter().filter(|c| !dict.contains(&format!("'issue.{c}':"))).collect();
        assert!(missing.is_empty(), "{locale}: faltam traduções para {missing:?}");
    }
}

#[test]
fn validation_issues_carry_codes() {
    // relatório com vários problemas: todos devem sair com código
    let def = nova_domain::report::ReportDefinition::from_json(
        r#"{ "meta": { "title": "", "paperSize": "A4" },
             "bands": [ { "type": "detail", "height": -1, "elements": [
               { "id": "e", "type": "expression", "expression": " ", "x": -5, "y": 0, "width": 10, "height": 5 } ] } ] }"#,
    )
    .unwrap();
    let issues = def.validate();
    assert!(issues.len() >= 3, "{issues:?}");
    assert!(issues.iter().all(|i| i.code.is_some()), "{issues:?}");
    let json = serde_json::to_value(&issues[0]).unwrap();
    assert!(json.get("code").is_some());
}
