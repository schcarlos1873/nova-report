//! Fase 5: paridade CLI × preview (mesmo SVG) e validação de barcode em tempo de design.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use nova_application::connection_resolver::ConnectionResolver;
use nova_application::{DocumentService, RenderService};
use nova_connectors::ConnectorRegistry;
use nova_connectors::store::{FsReportRepository, JsonProfileRepository};
use nova_connectors::vault::MemoryVault;
use nova_domain::ports::BarcodeEncoder;
use nova_domain::report::Severity;
use nova_engine::render::{ExtraFont, FontLibrary, ReportCompiler};
use nova_extensions::EnvironmentOptions;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("nr-bc-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn write_report(dir: &Path, value: &str) -> PathBuf {
    let def = serde_json::json!({
        "meta": { "title": "Barcode", "paperSize": "A4" },
        "bands": [ { "type": "reportHeader", "height": 60, "elements": [
            { "id": "c", "type": "barcode", "x": 10, "y": 5, "width": 80, "height": 18,
              "symbology": { "extension": "nova.barcode-zint", "id": "code128" }, "value": value },
            { "id": "q", "type": "barcode", "x": 100, "y": 5, "width": 25, "height": 25,
              "symbology": { "extension": "nova.barcode-zint", "id": "qrcode" }, "value": value, "size": { "mode": "fit" } }
        ] } ]
    });
    let path = dir.join("barcode.nrep");
    std::fs::write(&path, serde_json::to_vec_pretty(&def).unwrap()).unwrap();
    path
}

/// Mesma composição da CLI (`compose` em main.rs), sem fontes do sistema.
fn in_process(project: &Path, home: &Path) -> (RenderService, DocumentService) {
    // SAFETY: os testes deste arquivo usam o mesmo valor; a CLI recebe o mesmo por env.
    unsafe { std::env::set_var(nova_extensions::paths::HOME_ENV, home) };
    let env = nova_extensions::load_environment(
        &EnvironmentOptions { explicit_dirs: vec![], project_dir: Some(project.to_path_buf()), include_user: true },
        env!("CARGO_PKG_VERSION"),
    );
    let extra = env.fonts.into_iter().map(|f| ExtraFont { origin: f.origin, name: f.name, data: f.data }).collect();
    let fonts = Arc::new(FontLibrary::load_with(true, extra));
    let barcodes: Arc<dyn BarcodeEncoder> = Arc::new(env.registry);
    let resolver = ConnectionResolver::new(
        Arc::new(JsonProfileRepository::new(home.join("connections.json"))),
        Arc::new(MemoryVault::default()),
    );
    (
        RenderService::new(Arc::new(ConnectorRegistry::with_builtin_drivers()), resolver, ReportCompiler::new(fonts))
            .with_barcodes(barcodes.clone()),
        DocumentService::new(Arc::new(FsReportRepository)).with_barcodes(barcodes),
    )
}

#[tokio::test]
async fn cli_svg_equals_in_process_preview() {
    let dir = tmp("parity");
    let home = tmp("home");
    let report = write_report(&dir, "BOB-540-000123");
    let out = dir.join("svg");
    let status = Command::new(env!("CARGO_BIN_EXE_nova-report"))
        .args(["svg", report.to_str().unwrap(), out.to_str().unwrap()])
        .env(nova_extensions::paths::HOME_ENV, &home)
        .env("NOVA_CONNECTIONS", home.join("connections.json"))
        .output()
        .unwrap();
    assert!(status.status.success(), "{}", String::from_utf8_lossy(&status.stderr));
    let from_cli = std::fs::read_to_string(out.join("page_001.svg")).unwrap();

    let (render, docs) = in_process(&dir, &home);
    let (def, issues) = docs.open(&report).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    let preview = render.preview(&def, &HashMap::new(), Some(dir.clone()), false).await.unwrap();
    assert!(preview.warnings.is_empty(), "{:?}", preview.warnings);
    assert!(preview.pages_svg[0] == from_cli, "o SVG da CLI difere do preview");
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn design_time_validation_of_barcodes() {
    let dir = tmp("validate");
    let home = tmp("home");
    let (_, docs) = in_process(&dir, &home);
    let mut def = nova_domain::report::ReportDefinition::from_json(
        &serde_json::json!({
            "meta": { "title": "V", "paperSize": "A4" },
            "bands": [ { "type": "reportHeader", "height": 40, "elements": [
                { "id": "ok", "type": "barcode", "x": 0, "y": 0, "width": 80, "height": 15,
                  "symbology": { "extension": "nova.barcode-zint", "id": "code128" }, "value": "OK" },
                { "id": "longo", "type": "barcode", "x": 0, "y": 20, "width": 20, "height": 20,
                  "symbology": { "extension": "nova.barcode-zint", "id": "datamatrix" }, "value": "X" },
                { "id": "sem", "type": "barcode", "x": 100, "y": 0, "width": 30, "height": 15,
                  "symbology": { "extension": "acme.nada", "id": "ean13" }, "value": "1" },
                { "id": "expr", "type": "barcode", "x": 100, "y": 20, "width": 30, "height": 15,
                  "symbology": { "extension": "nova.barcode-zint", "id": "code128" }, "valueKind": "expression", "value": "Fields.x +" }
            ] } ]
        })
        .to_string(),
    )
    .unwrap();
    // dado fixo que o motor recusa (acima da capacidade do Data Matrix)
    if let nova_domain::report::ElementKind::Barcode(b) = &mut def.bands[0].elements[1].kind {
        b.value = "X".repeat(5000);
    }
    let issues = docs.validate(&def);
    let find = |id: &str| issues.iter().filter(|i| i.path.contains(&format!("[{id}]"))).collect::<Vec<_>>();
    assert!(find("ok").is_empty(), "{issues:?}");
    let longo = find("longo");
    assert_eq!(longo.len(), 1, "{issues:?}");
    assert_eq!(longo[0].severity, Severity::Error);
    assert!(longo[0].message.starts_with("TOO_LONG"), "{}", longo[0].message);
    let sem = find("sem");
    assert_eq!(sem[0].severity, Severity::Warning);
    assert!(sem[0].message.contains("placeholder"));
    assert_eq!(find("expr")[0].severity, Severity::Error, "sintaxe da expressão");
    std::fs::remove_dir_all(dir).ok();
}

/// Exemplo convertido de Rotulo_Bob_540.rpt: uma página A4 paisagem por bobina, sem avisos.
#[tokio::test]
async fn rotulo_bob_540_example_renders_one_page_per_roll() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let home = tmp("home");
    let (render, docs) = in_process(&examples, &home);
    let (def, issues) = docs.open(&examples.join("rotulo_bob_540.nrep")).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    let res = render.preview(&def, &HashMap::new(), Some(examples.clone()), false).await.unwrap();
    assert_eq!(res.stats.rows["Bobinas"], 6);
    assert_eq!(res.page_count, 6);
    assert!(res.warnings.is_empty(), "{:?}", res.warnings);
    assert!(res.page_width_mm > res.page_height_mm, "paisagem");
    // filtro por parâmetro: uma bobina
    let one = HashMap::from([("bobina".to_string(), serde_json::json!("SZ9A0608015003"))]);
    let res = render.preview(&def, &one, Some(examples), false).await.unwrap();
    assert_eq!(res.page_count, 1);
}

/// Canvas do designer (RF-BC-EL-06): SVG pela mesma engine; inválido vira placeholder + aviso.
#[tokio::test]
async fn barcode_preview_for_canvas() {
    let home = tmp("home");
    let (render, _) = in_process(&tmp("canvas"), &home);
    let el = |v: serde_json::Value| -> nova_domain::report::ReportElement {
        let mut base = serde_json::json!({ "id": "b", "x": 33, "y": 44, "width": 50, "height": 15, "type": "barcode",
            "symbology": { "extension": "nova.barcode-zint", "id": "code128" }, "value": "ABC-123" });
        base.as_object_mut().unwrap().extend(v.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    };
    let ok = render.barcode_preview(el(serde_json::json!({})), None).await.unwrap();
    assert!(ok.valid && !ok.sample && ok.warnings.is_empty(), "{:?}", ok.warnings);
    assert!(ok.svg.starts_with("<svg") && ok.svg.contains("50mm") || ok.svg.contains("141.73"), "página do tamanho do elemento");

    let bad = render
        .barcode_preview(el(serde_json::json!({ "symbology": { "extension": "nova.barcode-zint", "id": "datamatrix" }, "value": "X".repeat(5000) })), None)
        .await
        .unwrap();
    assert!(!bad.valid);
    assert!(bad.warnings[0].contains("TOO_LONG"), "{:?}", bad.warnings);

    let sample = render
        .barcode_preview(el(serde_json::json!({ "valueKind": "expression", "value": "Fields.codigo" })), Some("SZ9A001".into()))
        .await
        .unwrap();
    assert!(sample.valid && sample.sample);
}

/// Regressão: elemento mais largo que alto (ex.: Code 128 de 115 × 22 mm do rótulo) não pode
/// virar uma página em pé no canvas, o que distorcia as barras.
#[tokio::test]
async fn barcode_preview_keeps_element_proportions() {
    let home = tmp("home");
    let (render, _) = in_process(&tmp("canvas-prop"), &home);
    for (w, h) in [(115.0, 22.0), (14.0, 32.0), (20.0, 20.0)] {
        let el: nova_domain::report::ReportElement = serde_json::from_value(serde_json::json!({
            "id": "b", "x": 0, "y": 0, "width": w, "height": h, "type": "barcode",
            "symbology": { "extension": "nova.barcode-zint", "id": "code128" }, "value": "0123456789",
            "options": { "quiet-zones": false }, "size": { "mode": "fit" }, "hrt": { "show": false }
        }))
        .unwrap();
        let p = render.barcode_preview(el, None).await.unwrap();
        assert!(p.valid, "{:?}", p.warnings);
        let attr = |name: &str| -> f64 {
            let i = p.svg.find(&format!("{name}=\"")).unwrap() + name.len() + 2;
            p.svg[i..].split('p').next().unwrap().parse().unwrap()
        };
        let mm = 25.4 / 72.0;
        assert!((attr("width") * mm - w).abs() < 0.01 && (attr("height") * mm - h).abs() < 0.01, "{w}×{h}: {}", &p.svg[..120]);
    }
}

/// Inspeção visual (ignorado): grava os SVGs do canvas dos barcodes do rótulo em `$NOVA_DUMP_DIR`.
#[tokio::test]
#[ignore]
async fn dump_label_canvas_svgs() {
    let Some(dir) = std::env::var_os("NOVA_DUMP_DIR") else { return };
    let dir = PathBuf::from(dir);
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let (render, docs) = in_process(&examples, &tmp("home"));
    let (def, _) = docs.open(&examples.join("rotulo_bob_540.nrep")).unwrap();
    let mut html = String::from("<html><body style='background:#fff;font:12px sans-serif'>");
    for el in def.bands[0].elements.iter().filter(|e| matches!(e.kind, nova_domain::report::ElementKind::Barcode(_))) {
        let p = render.barcode_preview(el.clone(), Some("0123456789".into())).await.unwrap();
        let file = format!("{}.svg", el.id);
        std::fs::write(dir.join(&file), &p.svg).unwrap();
        html.push_str(&format!(
            "<p>{} ({} × {} mm)</p><img src='{file}' style='width:{}mm;height:{}mm;outline:1px dashed #aaa'>",
            el.id, el.width, el.height, el.width, el.height
        ));
    }
    std::fs::write(dir.join("index.html"), html + "</body></html>").unwrap();
}
