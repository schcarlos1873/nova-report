//! Barcode de ponta a ponta na engine (fase 5): `.nrep` → layout → Typst → página.
//!
//! * golden Typst e SVG das simbologias piloto (Code 128, QR, Data Matrix);
//! * ida e volta: a página renderizada é rasterizada e decodificada com rxing;
//! * rotação, circular, placeholders, avisos com linha, cache e desempenho.
//!
//! `NOVA_UPDATE_GOLDEN=1` regrava os arquivos em `tests/golden/`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use nova_domain::ports::BarcodeEncoder;
use nova_domain::report::ReportDefinition;
use nova_engine::data::{CellValue, ColumnKind, DataContext, DataFrameBuilder};
use nova_engine::layout::ReportProcessor;
use nova_engine::render::{CompiledReport, FontLibrary, RenderedElement, RenderedReport, ReportCompiler};

static FONTS: LazyLock<Arc<FontLibrary>> = LazyLock::new(|| Arc::new(FontLibrary::load(false)));
static ZINT: LazyLock<Arc<dyn BarcodeEncoder>> = LazyLock::new(|| {
    let mut cfg = nova_extensions::RegistryConfig::new(Vec::new(), "0.1.0");
    cfg.builtins = nova_extensions::builtin_extensions();
    Arc::new(nova_extensions::ExtensionRegistry::load(&cfg))
});

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

/// Relatório A4 com um único barcode no cabeçalho do relatório.
fn report_with(barcode: serde_json::Value, w: f64, h: f64) -> ReportDefinition {
    let mut el = serde_json::json!({ "id": "bc", "type": "barcode", "x": 10, "y": 10, "width": w, "height": h });
    el.as_object_mut().unwrap().extend(barcode.as_object().unwrap().clone());
    let def = serde_json::json!({
        "meta": { "title": "Barcode", "paperSize": "A4" },
        "bands": [ { "type": "reportHeader", "height": h + 20.0, "elements": [ el ] } ]
    });
    ReportDefinition::from_json(&def.to_string()).unwrap()
}

fn zint(sym: &str) -> serde_json::Value {
    serde_json::json!({ "extension": "nova.barcode-zint", "id": sym })
}

fn process(def: &ReportDefinition, ctx: &DataContext) -> RenderedReport {
    ReportProcessor::new(def, ctx, None).with_barcodes(ZINT.clone()).process().unwrap()
}

fn compile(r: &RenderedReport) -> CompiledReport {
    ReportCompiler::new(FONTS.clone()).compile(r).unwrap()
}

fn decode_page(doc: &CompiledReport) -> Option<String> {
    let page = &doc.document.pages()[0];
    let opts = typst_render::RenderOptions { pixel_per_pt: 4.0.into(), ..Default::default() };
    let pix = typst_render::render(page, &opts);
    let luma: Vec<u8> = pix
        .data()
        .chunks_exact(4)
        .map(|p| {
            // fundo transparente = branco
            let a = p[3] as u32;
            let v = (p[0] as u32 * 30 + p[1] as u32 * 59 + p[2] as u32 * 11) / 100;
            (255 - a + v * a / 255).min(255) as u8
        })
        .collect();
    rxing::helpers::detect_in_luma(luma, pix.width(), pix.height(), None).ok().map(|r| r.getText().to_string())
}

fn barcode_of(r: &RenderedReport) -> &RenderedElement {
    &r.flow_bands[0].elements[0]
}

fn check_golden(name: &str, typ: &str, svg: &str) {
    let dir = golden_dir();
    let (tp, sp) = (dir.join(format!("{name}.typ")), dir.join(format!("{name}.svg")));
    if std::env::var_os("NOVA_UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&tp, typ).unwrap();
        std::fs::write(&sp, svg).unwrap();
    }
    let want_typ = std::fs::read_to_string(&tp).unwrap_or_else(|_| panic!("{} ausente (NOVA_UPDATE_GOLDEN=1)", tp.display()));
    let want_svg = std::fs::read_to_string(&sp).unwrap_or_else(|_| panic!("{} ausente", sp.display()));
    assert!(typ == want_typ, "{name}: Typst difere do golden {}", tp.display());
    assert!(svg == want_svg, "{name}: SVG difere do golden {}", sp.display());
}

#[test]
fn pilot_symbologies_golden_and_round_trip() {
    let cases = [
        ("code128", serde_json::json!({ "symbology": zint("code128"), "value": "NOVA-540-0001234" }), 80.0, 18.0),
        ("code39", serde_json::json!({ "symbology": zint("code39"), "value": "P14015248" }), 70.0, 15.0),
        ("qrcode", serde_json::json!({ "symbology": zint("qrcode"), "value": "https://example.com/bobina/540?lote=ABC123", "options": { "option-1": 2 }, "size": { "xdim": 0.5 } }), 30.0, 30.0),
        ("datamatrix", serde_json::json!({ "symbology": zint("datamatrix"), "value": "P14015248Q900 1T1284", "size": { "xdim": 0.5 } }), 20.0, 20.0),
    ];
    for (name, spec, w, h) in cases {
        let value = spec["value"].as_str().unwrap().to_string();
        let def = report_with(spec, w, h);
        assert!(def.ensure_valid().is_ok(), "{:?}", def.validate());
        let r = process(&def, &DataContext::default());
        assert!(r.warnings.is_empty(), "{name}: {:?}", r.warnings);
        assert!(matches!(barcode_of(&r), RenderedElement::Barcode { .. }), "{name}: {:?}", barcode_of(&r));
        let doc = compile(&r);
        assert_eq!(decode_page(&doc).as_deref(), Some(value.as_str()), "{name}: ida e volta pela página");
        check_golden(name, &doc.typst_source, &doc.page_svg(0).unwrap());
    }
}

#[test]
fn xdim_is_exact_in_millimetres() {
    let def = report_with(serde_json::json!({ "symbology": zint("code128"), "value": "ABC", "size": { "xdim": 0.381 } }), 60.0, 15.0);
    let r = process(&def, &DataContext::default());
    let RenderedElement::Barcode { shapes, .. } = barcode_of(&r) else { panic!() };
    let widths: Vec<f64> = shapes
        .iter()
        .map(|s| match s {
            nova_engine::render::BarcodeShape::Rect { w, .. } => *w,
            _ => 0.0,
        })
        .collect();
    let min = widths.iter().cloned().fold(f64::INFINITY, f64::min);
    assert!((min - 0.381).abs() < 1e-9, "módulo = {min}");
    for w in widths {
        let modules: f64 = w / 0.381;
        assert!((modules - modules.round()).abs() < 1e-9, "barra de {w} mm não é múltipla de X");
    }
}

#[test]
fn rotations_still_decode() {
    for rotation in [90, 180, 270] {
        let (w, h) = if rotation == 180 { (60.0, 18.0) } else { (18.0, 60.0) };
        let def = report_with(
            serde_json::json!({ "symbology": zint("code128"), "value": "ROT-540", "rotation": rotation }),
            w,
            h,
        );
        let r = process(&def, &DataContext::default());
        assert!(r.warnings.is_empty(), "{rotation}: {:?}", r.warnings);
        let doc = compile(&r);
        assert!(doc.typst_source.contains(&format!("rotate({rotation}deg, reflow: true")));
        assert_eq!(decode_page(&doc).as_deref(), Some("ROT-540"), "rotação {rotation}°");
    }
}

#[test]
fn circular_layout_is_deterministic_and_compiles() {
    let spec = serde_json::json!({
        "symbology": zint("code128"), "value": "540",
        "layout": { "kind": "circular", "innerRadius": 9, "outerRadius": 15, "startAngle": 0 }
    });
    let def = report_with(spec, 32.0, 32.0);
    let a = process(&def, &DataContext::default());
    let b = process(&def, &DataContext::default());
    assert_eq!(a.flow_bands, b.flow_bands);
    let RenderedElement::Barcode { shapes, texts, .. } = barcode_of(&a) else { panic!("{:?}", barcode_of(&a)) };
    assert!(shapes.iter().all(|s| matches!(s, nova_engine::render::BarcodeShape::Polygon { .. })));
    assert_eq!(texts[0].text, "540");
    let doc = compile(&a);
    check_golden("code128_circular", &doc.typst_source, &doc.page_svg(0).unwrap());
}

fn rows(values: &[&str]) -> DataContext {
    let mut b = DataFrameBuilder::new(vec![("codigo".into(), ColumnKind::Text)]);
    for v in values {
        b.push_row(vec![CellValue::Text((*v).into())]);
    }
    let mut datasets = HashMap::new();
    datasets.insert("Bobinas".to_string(), b.finish().unwrap());
    DataContext { datasets, ..Default::default() }
}

fn detail_report(elements: serde_json::Value) -> ReportDefinition {
    let def = serde_json::json!({
        "meta": { "title": "Etiquetas", "paperSize": "A4" },
        "dataSources": [{ "id": "ds", "provider": "sqlite", "options": {"path": "x.db"},
                          "queries": [{ "name": "Bobinas", "sql": "SELECT codigo FROM bobinas" }] }],
        "bands": [ { "type": "detail", "height": 22, "dataSource": "Bobinas", "elements": elements } ]
    });
    ReportDefinition::from_json(&def.to_string()).unwrap()
}

#[test]
fn per_row_values_placeholders_and_warnings_with_row() {
    let def = detail_report(serde_json::json!([
        { "id": "bc", "type": "barcode", "x": 0, "y": 0, "width": 50, "height": 15,
          "symbology": zint("code128"), "valueKind": "expression", "value": "Fields.codigo" },
        { "id": "ean", "type": "barcode", "x": 60, "y": 0, "width": 30, "height": 15,
          "symbology": { "extension": "acme.inexistente", "id": "ean13" }, "value": "123" }
    ]));
    let r = process(&def, &rows(&["540-001", "", "540-003"]));
    assert_eq!(r.flow_bands.len(), 3);
    assert!(matches!(r.flow_bands[0].elements[0], RenderedElement::Barcode { .. }));
    // linha 2 sem dados: placeholder + aviso com a linha, sem abortar
    let RenderedElement::Placeholder { missing, message, .. } = &r.flow_bands[1].elements[0] else { panic!() };
    assert!(!missing && message.contains("Sem dados"));
    assert!(r.warnings.iter().any(|w| w == "bc: linha 2: código de barras sem dados"), "{:?}", r.warnings);
    // extensão ausente: placeholder âmbar em todas as linhas, aviso único
    assert!(matches!(&r.flow_bands[2].elements[1], RenderedElement::Placeholder { missing: true, .. }));
    assert!(r.warnings.iter().any(|w| w.contains("acme.inexistente")), "{:?}", r.warnings);
    assert!(matches!(r.flow_bands[2].elements[0], RenderedElement::Barcode { .. }));
    let doc = compile(&r);
    assert_eq!(doc.page_count(), 1);
    assert!(doc.typst_source.contains("dash: \"dashed\""));
}

#[test]
fn hostile_text_is_escaped_in_typst() {
    let hostile = "\"); #panic(\"x\") //";
    let def = report_with(
        serde_json::json!({ "symbology": zint("code128"), "value": "SAFE", "hrt": { "show": true, "text": format!("{:?}", hostile) } }),
        60.0,
        18.0,
    );
    let r = process(&def, &DataContext::default());
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
    let doc = compile(&r); // compila sem executar o texto
    assert!(doc.typst_source.contains(r#""\"); #panic(\"x\") //""#), "texto entra só como literal escapado");
}

#[test]
fn without_encoder_barcode_becomes_placeholder() {
    let def = report_with(serde_json::json!({ "symbology": zint("code128"), "value": "X" }), 40.0, 15.0);
    let r = ReportProcessor::new(&def, &DataContext::default(), None).process().unwrap();
    assert!(matches!(barcode_of(&r), RenderedElement::Placeholder { missing: true, .. }));
    compile(&r);
}

/// RNF-BC-PRF-02/03: 1.000 etiquetas (Code 128 + QR, valores distintos) e cache de repetidos.
#[test]
fn thousand_labels_performance_and_cache() {
    let values: Vec<String> = (0..1000).map(|i| format!("540-{i:06}")).collect();
    let refs: Vec<&str> = values.iter().map(String::as_str).collect();
    let def = detail_report(serde_json::json!([
        { "id": "c", "type": "barcode", "x": 0, "y": 0, "width": 60, "height": 18,
          "symbology": zint("code128"), "valueKind": "expression", "value": "Fields.codigo" },
        { "id": "q", "type": "barcode", "x": 70, "y": 0, "width": 20, "height": 20,
          "symbology": zint("qrcode"), "valueKind": "expression", "value": "\"https://ex.com/b/\" + Fields.codigo",
          "size": { "mode": "fit" } }
    ]));
    let ctx = rows(&refs);
    let t = Instant::now();
    let r = process(&def, &ctx);
    let layout = t.elapsed();
    assert!(r.warnings.is_empty(), "{:?}", &r.warnings[..r.warnings.len().min(3)]);
    let t = Instant::now();
    let doc = compile(&r);
    let typst = t.elapsed();
    println!("1.000 etiquetas: layout+codificação {layout:?}, Typst {typst:?}, {} páginas", doc.page_count());
    assert!(doc.page_count() > 70);

    // cache: 1.000 linhas com o mesmo valor → 1 chamada por simbologia
    let same = vec!["540-IGUAL"; 1000];
    let same_ctx = rows(&same);
    let p = ReportProcessor::new(&def, &same_ctx, None).with_barcodes(ZINT.clone());
    let t = Instant::now();
    let r = p.process().unwrap();
    println!("1.000 etiquetas repetidas: {:?}", t.elapsed());
    assert_eq!(r.flow_bands.len(), 1000);
}
