use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use nova_domain::report::*;

use super::*;
use crate::data::{CellValue, ColumnKind, DataContext, DataFrameBuilder};
use crate::render::{FontLibrary, ReportCompiler, RenderedElement};

static FONTS: LazyLock<Arc<FontLibrary>> = LazyLock::new(|| Arc::new(FontLibrary::load(false)));

fn report() -> ReportDefinition {
    let json = r##"{
      "meta": { "title": "Vendas por Cliente", "paperSize": "A4" },
      "dataSources": [{ "id": "ds", "provider": "sqlite", "options": {"path": "x.db"},
                        "queries": [{ "name": "Pedidos", "sql": "SELECT * FROM pedidos" }] }],
      "groups": [{ "name": "cli", "expression": "Fields.cliente" }],
      "bands": [
        { "type": "pageHeader", "height": 12, "elements": [
          { "id": "t", "type": "label", "text": "Vendas", "x": 0, "y": 0, "width": 100, "height": 8 } ]},
        { "type": "groupHeader", "group": "cli", "height": 8, "elements": [
          { "id": "gh", "type": "expression", "expression": "\"Cliente: \" + Fields.cliente", "x": 0, "y": 0, "width": 100, "height": 8 } ]},
        { "type": "detail", "height": 6, "dataSource": "Pedidos", "elements": [
          { "id": "v", "type": "expression", "expression": "Fields.valor", "format": "currency:BRL",
            "colorExpression": "IIF(Fields.valor < 0, '#DC2626', '#000000')",
            "x": 100, "y": 0, "width": 40, "height": 6 } ]},
        { "type": "groupFooter", "group": "cli", "height": 8, "elements": [
          { "id": "gf", "type": "expression", "expression": "SUM(\"valor\")", "format": "number:2", "x": 100, "y": 0, "width": 40, "height": 8 } ]},
        { "type": "pageFooter", "height": 8, "elements": [
          { "id": "pg", "type": "label", "text": "Página {PAGE} de {PAGES}", "x": 0, "y": 0, "width": 60, "height": 6 } ]},
        { "type": "reportFooter", "height": 30, "elements": [
          { "id": "tot", "type": "expression", "expression": "Format.currency(SUM('valor'), 'BRL')", "x": 0, "y": 0, "width": 60, "height": 8 },
          { "id": "tb", "type": "table", "dataSource": "Pedidos", "x": 0, "y": 10, "width": 120, "height": 20,
            "zebraBackground": "#F8FAFC",
            "columns": [
              { "header": "Cliente", "expression": "Fields.cliente", "width": 60 },
              { "header": "Valor", "expression": "Fields.valor", "width": 40, "align": "right", "format": "number:2", "footer": "SUM(\"valor\")" }
            ] }
        ]}
      ]
    }"##;
    ReportDefinition::from_json(json).unwrap()
}

fn data(rows: usize) -> DataContext {
    let mut b = DataFrameBuilder::new(vec![("cliente".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float)]);
    for i in 0..rows {
        let cli = ["Ana", "Bruno", "Carla"][i * 3 / rows.max(1)];
        b.push_row(vec![CellValue::Text(cli.into()), CellValue::Float(if i == 1 { -10.0 } else { 100.0 })]);
    }
    let mut datasets = HashMap::new();
    datasets.insert("Pedidos".to_string(), b.finish().unwrap());
    DataContext { datasets, ..Default::default() }
}

fn texts(band: &crate::render::RenderedBand) -> Vec<String> {
    band.elements
        .iter()
        .filter_map(|e| match e {
            RenderedElement::TextBox { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn group_breaks_and_aggregates() {
    let def = report();
    assert!(def.ensure_valid().is_ok(), "{:?}", def.validate());
    let ctx = data(6);
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let seq: Vec<_> = out.flow_bands.iter().map(|b| b.source_band_id.clone()).collect();
    assert_eq!(
        seq,
        vec![
            "group_header_1", "detail_1", "detail_1", "group_footer_1",
            "group_header_1", "detail_1", "detail_1", "group_footer_1",
            "group_header_1", "detail_1", "detail_1", "group_footer_1",
            "report_footer_1",
        ]
    );
    assert_eq!(texts(&out.flow_bands[0]), vec!["Cliente: Ana"]);
    assert_eq!(texts(&out.flow_bands[3]), vec!["90,00"]);
    assert_eq!(texts(&out.flow_bands[12])[0], "R$ 490,00");
    let RenderedElement::TextBox { color_hex, .. } = &out.flow_bands[2].elements[0] else { panic!() };
    assert_eq!(color_hex, "#DC2626");
}

#[test]
fn chart_round_trip_preview_and_pdf() {
    let def = ReportDefinition::from_json(include_str!("../../../../../examples/vendas_grafico.nrep")).unwrap();
    def.ensure_valid().unwrap();
    let json = def.to_canonical_json().unwrap();
    assert_eq!(ReportDefinition::from_json(&json).unwrap(), def);
    let mut builder = DataFrameBuilder::new(vec![
        ("ano".into(), ColumnKind::Text), ("regiao".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float),
    ]);
    builder.push_row(vec![CellValue::Text("2025".into()), CellValue::Text("A & B".into()), CellValue::Float(-12.)]);
    builder.push_row(vec![CellValue::Text("2025".into()), CellValue::Text("Sul".into()), CellValue::Float(20.)]);
    let mut ctx = DataContext::default();
    ctx.datasets.insert("Pedidos".into(), builder.finish().unwrap());
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    assert!(matches!(out.flow_bands[0].elements[0], RenderedElement::Image { .. }));
    let RenderedElement::Image { virtual_path, .. } = &out.flow_bands[0].elements[1] else { panic!("segundo gráfico ausente") };
    let svg = std::str::from_utf8(&out.assets[virtual_path]).unwrap();
    assert!(svg.contains("Sul") && svg.contains("Máximo") && !svg.contains("A &amp; B"));
    let doc = ReportCompiler::new(FONTS.clone()).compile(&out).unwrap();
    assert_eq!(doc.page_count(), 1);
    assert!(doc.page_svg(0).unwrap().starts_with("<svg"));
    assert!(doc.to_pdf().unwrap().starts_with(b"%PDF"));
}

#[test]
fn compiles_to_multi_page_pdf_and_svg() {
    let def = report();
    let ctx = data(240);
    let rendered = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    let compiler = ReportCompiler::new(FONTS.clone());
    let compiled = compiler.compile(&rendered).unwrap_or_else(|e| panic!("{e}"));
    assert!(compiled.page_count() > 3, "páginas: {}", compiled.page_count());
    let pdf = compiled.to_pdf().unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let svg = compiled.page_svg(0).unwrap();
    assert!(svg.starts_with("<svg"));
}

/// Critério de aceite da Fase 1: preview < 50 ms para relatórios de até 50 páginas
/// (layout + Typst com caches quentes, como no designer). Rode com:
/// `cargo test -p nova-engine --release -- --ignored --nocapture perf_`
#[test]
#[ignore]
fn perf_50_pages_warm_preview() {
    let def = report();
    let ctx = data(2_000);
    let compiler = ReportCompiler::new(FONTS.clone());
    let mut pages = 0;
    for i in 0..4 {
        let t = std::time::Instant::now();
        let rendered = ReportProcessor::new(&def, &ctx, None).process().unwrap();
        let layout = t.elapsed();
        let compiled = compiler.compile(&rendered).unwrap();
        let svg_start = std::time::Instant::now();
        let first_page = compiled.page_svg(0).unwrap();
        pages = compiled.page_count();
        println!(
            "rodada {i}: {pages} páginas · layout {:?} · typst {} ms · svg pág.1 {:?} ({} KB) · total {:?}",
            layout,
            compiled.compile_ms,
            svg_start.elapsed(),
            first_page.len() / 1024,
            t.elapsed()
        );
    }
    assert!(pages >= 40, "{pages}");
}

#[test]
fn image_refs_and_report_info() {
    const PNG_1PX: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
    let mut def = report();
    let img = |name: &str, kind, value: String, field: Option<&str>| ImageResource {
        name: name.into(), kind, value, mime_type: None, query: field.map(|_| "Pedidos".into()), field: field.map(Into::into),
    };
    def.images = vec![
        img("logo", ImageKind::Embedded, format!("data:image/png;base64,{PNG_1PX}"), None),
        img("foto", ImageKind::Database, String::new(), Some("foto")),
    ];
    def.meta.author = Some("Equipe".into());
    def.source_path = Some("/tmp/vendas.nrep".into());
    let header = def.bands.iter_mut().find(|b| b.band_type == BandType::PageHeader).unwrap();
    let mut el = header.elements[0].clone();
    for (id, kind) in [
        ("logo", ElementKind::Image { source: "image:logo".into(), fit: ImageFit::Contain }),
        ("foto", ElementKind::Image { source: "image:foto".into(), fit: ImageFit::Contain }),
        ("info", ElementKind::Expression { expression: "Report.FileName + '|' + Report.Author".into(), format: None }),
    ] {
        el.id = id.into();
        el.kind = kind;
        header.elements.push(el.clone());
    }
    assert!(def.ensure_valid().is_ok(), "{:?}", def.validate());

    let mut b = DataFrameBuilder::new(vec![("cliente".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float), ("foto".into(), ColumnKind::Text)]);
    b.push_row(vec![CellValue::Text("Ana".into()), CellValue::Float(1.0), CellValue::Text(PNG_1PX.into())]);
    let mut datasets = HashMap::new();
    datasets.insert("Pedidos".to_string(), b.finish().unwrap());
    let ctx = DataContext { datasets, ..Default::default() };

    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let header = out.page_header.as_ref().unwrap();
    let images = header.elements.iter().filter(|e| matches!(e, RenderedElement::Image { .. })).count();
    assert_eq!(images, 2);
    assert!(texts(header).contains(&"vendas.nrep|Equipe".to_string()));
    assert_eq!(out.assets.len(), 1, "logo e foto geram a mesma data URI e compartilham o recurso: {:?}", out.assets.keys());
}

fn matrix_report(matrix: &str) -> ReportDefinition {
    let json = format!(
        r##"{{
      "meta": {{ "title": "Matriz", "paperSize": "A4", "orientation": "landscape" }},
      "dataSources": [{{ "id": "ds", "provider": "sqlite", "options": {{"path": "x.db"}},
                        "queries": [{{ "name": "Vendas", "sql": "SELECT * FROM vendas" }}] }}],
      "bands": [
        {{ "type": "reportHeader", "height": 30, "elements": [
          {{ "id": "mx", "type": "matrix", "dataSource": "Vendas", "x": 0, "y": 0, "width": 150, "height": 30, {matrix} }} ]}}
      ]
    }}"##
    );
    ReportDefinition::from_json(&json).unwrap()
}

/// regiao, cidade, ano, valor (ano 2024 sem vendas em Recife; uma região nula).
fn sales() -> DataContext {
    let mut b = DataFrameBuilder::new(vec![
        ("regiao".into(), ColumnKind::Text),
        ("cidade".into(), ColumnKind::Text),
        ("ano".into(), ColumnKind::Int),
        ("valor".into(), ColumnKind::Float),
    ]);
    let rows: [(Option<&str>, &str, i64, f64); 7] = [
        (Some("Sul"), "Curitiba", 2023, 10.0),
        (Some("Nordeste"), "Recife", 2023, 5.0),
        (Some("Sul"), "Porto Alegre", 2024, 7.0),
        (Some("Sul"), "Curitiba", 2024, 3.0),
        (Some("Sul"), "Curitiba", 2023, 2.0),
        (None, "Desconhecida", 2024, 1.0),
        (Some("Nordeste"), "Salvador", 2024, 4.0),
    ];
    for (r, c, a, v) in rows {
        b.push_row(vec![
            r.map_or(CellValue::Null, |s| CellValue::Text(s.into())),
            CellValue::Text(c.into()),
            CellValue::Int(a),
            CellValue::Float(v),
        ]);
    }
    let mut datasets = HashMap::new();
    datasets.insert("Vendas".to_string(), b.finish().unwrap());
    DataContext { datasets, ..Default::default() }
}

fn matrix_of(out: &crate::render::RenderedReport) -> (Vec<Vec<String>>, Vec<Vec<String>>, Vec<f64>) {
    let RenderedElement::Table { headers, rows, columns_width_mm, .. } = &out.flow_bands[0].elements[0] else { panic!("sem tabela") };
    let t = |v: &Vec<Vec<crate::render::TableCell>>| v.iter().map(|r| r.iter().map(|c| c.text.clone()).collect()).collect();
    (t(headers), t(rows), columns_width_mm.clone())
}

#[test]
fn matrix_nested_rows_with_subtotals_and_column_total() {
    let def = matrix_report(
        r#""rowGroups": [
             { "name": "regiao", "expression": "Fields.regiao", "label": "Região", "total": true },
             { "name": "cidade", "expression": "Fields.cidade", "label": "Cidade", "total": true, "totalLabel": "Subtotal" } ],
           "columnGroups": [ { "name": "ano", "expression": "Fields.ano", "total": true } ],
           "values": [ { "caption": "Valor", "expression": "Fields.valor", "format": "number:1" } ]"#,
    );
    assert!(def.ensure_valid().is_ok(), "{:?}", def.validate());
    let out = ReportProcessor::new(&def, &sales(), None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let (headers, rows, widths) = matrix_of(&out);
    assert_eq!(headers, vec![vec!["Região", "Cidade", "2023", "2024", "Total"]]);
    assert_eq!(widths.len(), 5);
    assert_eq!(
        rows,
        vec![
            vec!["Nordeste", "Recife", "5,0", "", "5,0"],
            vec!["Salvador", "", "4,0", "4,0"],
            vec!["Subtotal", "5,0", "4,0", "9,0"],
            vec!["Sul", "Curitiba", "12,0", "3,0", "15,0"],
            vec!["Porto Alegre", "", "7,0", "7,0"],
            vec!["Subtotal", "12,0", "10,0", "22,0"],
            vec!["(vazio)", "Desconhecida", "", "1,0", "1,0"],
            vec!["Subtotal", "", "1,0", "1,0"],
            vec!["Total", "17,0", "15,0", "32,0"],
        ]
    );
    let RenderedElement::Table { rows: cells, .. } = &out.flow_bands[0].elements[0] else { panic!() };
    assert_eq!(cells[0][0].rowspan, 3, "região mescla cidades + subtotal");
    assert_eq!(cells[8][0].colspan, 2, "total geral ocupa as colunas de cabeçalho");
    assert!(cells[8][1].bold);

    // compila no Typst (rowspan/colspan válidos)
    let compiled = ReportCompiler::new(FONTS.clone()).compile(&out).unwrap_or_else(|e| panic!("{e}"));
    assert!(compiled.to_pdf().unwrap().starts_with(b"%PDF"));
}

#[test]
fn matrix_multiple_measures_desc_sort_and_nested_columns() {
    let def = matrix_report(
        r#""rowGroups": [ { "name": "ano", "expression": "Fields.ano", "sort": "desc" } ],
           "columnGroups": [
             { "name": "regiao", "expression": "COALESCE(Fields.regiao, 'N/D')" },
             { "name": "cidade", "expression": "Fields.cidade", "total": true } ],
           "values": [
             { "caption": "Soma", "expression": "Fields.valor" },
             { "caption": "Qtd", "expression": "Fields.valor", "aggregate": "count" } ],
           "cornerText": "Vendas""#,
    );
    let out = ReportProcessor::new(&def, &sales(), None).process().unwrap();
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("ultrapassa a largura útil"), "largura excedida é avisada, não truncada");
    let (headers, rows, widths) = matrix_of(&out);
    assert_eq!(headers[0], vec!["Vendas", "N/D", "Nordeste", "Sul"]);
    assert_eq!(headers[1], vec!["Desconhecida", "Total", "Recife", "Salvador", "Total", "Curitiba", "Porto Alegre", "Total"]);
    assert_eq!(headers[2][0], "ano");
    assert_eq!(headers[2].len(), 1 + 8 * 2);
    assert_eq!(widths.len(), 1 + 8 * 2);
    assert_eq!(rows[0][0], "2024");
    assert_eq!(rows[1][0], "2023");
    // Sul/Curitiba em 2023: soma 12, 2 registros
    assert_eq!(&rows[1][11..13], &["12".to_string(), "2".to_string()]);
    let RenderedElement::Table { headers: cells, .. } = &out.flow_bands[0].elements[0] else { panic!() };
    assert_eq!(cells[0][0].rowspan, 2);
    assert_eq!(cells[0][3].colspan, 6, "Sul = (Curitiba, Porto Alegre, Total) × 2 medidas");
    ReportCompiler::new(FONTS.clone()).compile(&out).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn matrix_limits_columns_and_flags_non_numeric_values() {
    let def = matrix_report(
        r#""rowGroups": [ { "name": "regiao", "expression": "Fields.regiao" } ],
           "columnGroups": [ { "name": "cidade", "expression": "Fields.cidade" } ],
           "values": [ { "caption": "V", "expression": "Fields.cidade" } ],
           "maxColumns": 2"#,
    );
    let out = ReportProcessor::new(&def, &sales(), None).process().unwrap();
    let (_, rows, widths) = matrix_of(&out);
    assert_eq!(widths.len(), 3);
    assert!(out.warnings.iter().any(|w| w.contains("limitada a 2 de 5")), "{:?}", out.warnings);
    assert!(out.warnings.iter().any(|w| w.contains("não numéricos")), "{:?}", out.warnings);
    assert!(rows.iter().flatten().any(|c| c == "#ERRO"));
}

#[test]
fn matrix_empty_dataset_and_missing_dataset() {
    let def = matrix_report(
        r#""rowGroups": [ { "name": "regiao", "expression": "Fields.regiao" } ],
           "values": [ { "caption": "V", "expression": "Fields.valor" } ]"#,
    );
    let mut ctx = sales();
    let empty = ctx.datasets["Vendas"].head(Some(0));
    ctx.datasets.insert("Vendas".into(), empty);
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    let (headers, rows, _) = matrix_of(&out);
    assert_eq!(headers, vec![vec!["regiao", "V"]]);
    assert_eq!(rows, vec![vec!["Sem dados"]]);
    ReportCompiler::new(FONTS.clone()).compile(&out).unwrap_or_else(|e| panic!("{e}"));

    let out = ReportProcessor::new(&def, &DataContext::default(), None).process().unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("não carregado")));
}

#[test]
fn matrix_round_trips_and_validates() {
    let def = matrix_report(
        r#""rowGroups": [ { "name": "g", "expression": "Fields.regiao" }, { "name": "g", "expression": "" } ],
           "values": []"#,
    );
    let json = def.to_canonical_json().unwrap();
    assert_eq!(ReportDefinition::from_json(&json).unwrap(), def);
    assert!(json.contains("\"type\": \"matrix\""));
    let msgs: Vec<_> = def.validate().into_iter().map(|i| i.message).collect();
    assert!(msgs.iter().any(|m| m.contains("sem valores")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("duplicado")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("expressão vazia")), "{msgs:?}");
    assert!(!def.is_parameter_only_query("Vendas"));
}

#[test]
fn every_chart_type_validates_and_compiles_to_pdf() {
    use nova_domain::report::{ChartType, ElementKind};
    let base = ReportDefinition::from_json(include_str!("../../../../../examples/vendas_grafico.nrep")).unwrap();
    let mut builder = DataFrameBuilder::new(vec![
        ("ano".into(), ColumnKind::Int), ("regiao".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float),
    ]);
    for (ano, regiao, valor) in [(2024, "Sul", 10.), (2024, "Norte", 4.), (2025, "Sul", 20.), (2025, "Norte", 7.), (2026, "Sul", 15.)] {
        builder.push_row(vec![CellValue::Int(ano), CellValue::Text(regiao.into()), CellValue::Float(valor)]);
    }
    let mut ctx = DataContext::default();
    ctx.datasets.insert("Pedidos".into(), builder.finish().unwrap());
    for kind in ChartType::ALL {
        let mut def = base.clone();
        def.bands[0].elements.truncate(1);
        let ElementKind::Chart(c) = &mut def.bands[0].elements[0].kind else { panic!() };
        c.chart_type = kind;
        if kind.single_series() { c.series_field.clear(); }
        let extra = kind.value_roles().map_or(0, |r| r.len() - 1);
        c.additional_values = (0..extra).map(|_| serde_json::from_str(r#"{"field":"valor","aggregate":"max"}"#).unwrap()).collect();
        def.ensure_valid().unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
        let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
        assert!(out.warnings.is_empty(), "{kind:?}: {:?}", out.warnings);
        let doc = ReportCompiler::new(FONTS.clone()).compile(&out).unwrap();
        assert!(doc.to_pdf().unwrap().starts_with(b"%PDF"), "{kind:?}");
    }
}

#[test]
fn incomplete_chart_renders_placeholder_without_querying_data() {
    use nova_domain::report::ElementKind;
    let mut def = ReportDefinition::from_json(include_str!("../../../../../examples/vendas_grafico.nrep")).unwrap();
    def.bands[0].elements.truncate(1);
    let ElementKind::Chart(c) = &mut def.bands[0].elements[0].kind else { panic!() };
    c.value_field.clear();
    c.data_source.clear();
    // Nenhum dataset carregado: o quadro não depende de dados.
    let out = ReportProcessor::new(&def, &DataContext::default(), None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let RenderedElement::Image { virtual_path, .. } = &out.flow_bands[0].elements[0] else { panic!("quadro ausente") };
    let svg = std::str::from_utf8(&out.assets[virtual_path]).unwrap();
    assert!(svg.contains("Configure o gráfico"), "{svg}");
    let doc = ReportCompiler::new(FONTS.clone()).compile(&out).unwrap();
    assert!(doc.page_svg(0).unwrap().starts_with("<svg"));
}

/// Gráfico na banda Detail filtrado pela linha corrente (`Parent.regiao`).
fn detail_chart(kind: &str, extra_values: usize) -> (ReportDefinition, DataContext) {
    let additional: Vec<String> = (0..extra_values).map(|_| r#"{"field":"valor","aggregate":"max"}"#.to_string()).collect();
    let json = format!(r##"{{
      "meta": {{ "title": "Detail", "paperSize": "A4" }},
      "dataSources": [{{ "id": "ds", "provider": "sqlite", "options": {{"path": "x.db"}},
                        "queries": [{{ "name": "Regioes", "sql": "x" }}, {{ "name": "Pedidos", "sql": "y" }}] }}],
      "bands": [{{ "type": "detail", "height": 40, "dataSource": "Regioes", "elements": [
          {{ "id": "g", "type": "chart", "chartType": "{kind}", "dataSource": "Pedidos",
             "categoryField": "{cat}", "valueField": "valor", "aggregate": "sum", "dataLabels": true,
             "additionalValues": [{}], "rowFilter": "Fields.regiao == Parent.regiao",
             "x": 0, "y": 0, "width": 90, "height": 38 }} ]}}]
    }}"##, additional.join(","), cat = if ChartType::ALL.iter().any(|k| serde_json::to_string(k).unwrap() == format!("\"{kind}\"") && k.numeric_category()) { "x" } else { "mes" });
    let def = ReportDefinition::from_json(&json).unwrap();
    let mut regions = DataFrameBuilder::new(vec![("regiao".into(), ColumnKind::Text)]);
    for r in ["Sul", "Norte", "Leste", "Sul"] {
        regions.push_row(vec![CellValue::Text(r.into())]);
    }
    let mut orders = DataFrameBuilder::new(vec![
        ("regiao".into(), ColumnKind::Text), ("mes".into(), ColumnKind::Text), ("x".into(), ColumnKind::Int), ("valor".into(), ColumnKind::Float),
    ]);
    for (r, m, x, v) in [("Sul", "Jan", 1, 10.), ("Sul", "Fev", 2, 5.), ("Norte", "Jan", 1, 7.), ("Norte", "Fev", 2, 2.), ("Leste", "Jan", 1, 3.), ("Oeste", "Jan", 1, 99.)] {
        orders.push_row(vec![CellValue::Text(r.into()), CellValue::Text(m.into()), CellValue::Int(x), CellValue::Float(v)]);
    }
    let mut ctx = DataContext::default();
    ctx.datasets.insert("Regioes".into(), regions.finish().unwrap());
    ctx.datasets.insert("Pedidos".into(), orders.finish().unwrap());
    (def, ctx)
}

fn chart_images(out: &RenderedReport) -> Vec<(String, String)> {
    out.flow_bands.iter().flat_map(|b| &b.elements).filter_map(|e| match e {
        RenderedElement::Image { virtual_path, .. } => Some((virtual_path.clone(), String::from_utf8(out.assets[virtual_path].clone()).unwrap())),
        _ => None,
    }).collect()
}

#[test]
fn detail_chart_is_filtered_by_parent_row_and_cached_per_value() {
    let (def, ctx) = detail_chart("column", 0);
    def.ensure_valid().unwrap();
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let images = chart_images(&out);
    assert_eq!(images.len(), 4, "uma imagem por linha da banda");
    // Sul, Norte e Leste: três imagens diferentes; a 2ª linha "Sul" reaproveita a 1ª.
    let distinct: std::collections::BTreeSet<_> = images.iter().map(|i| &i.0).collect();
    assert_eq!(distinct.len(), 3);
    assert_eq!(images[0].0, images[3].0);
    // Totais por mês de cada região, conferidos contra os dados de entrada (Oeste nunca aparece).
    for (svg, expected) in [(&images[0].1, ["10", "5"]), (&images[1].1, ["7", "2"])] {
        for value in expected {
            assert!(svg.contains(&format!(">{value}<")), "{value}: {svg}");
        }
        assert!(!svg.contains(">99<"));
    }
    assert!(images[2].1.contains(">3<") && !images[2].1.contains("Fev"));
}

#[test]
fn every_chart_type_renders_in_detail_bound_by_parent() {
    for kind in ChartType::ALL {
        let name = serde_json::to_string(&kind).unwrap().trim_matches('"').to_string();
        let extra = kind.value_roles().map_or(0, |r| r.len() - 1);
        let (def, ctx) = detail_chart(&name, extra);
        def.ensure_valid().unwrap_or_else(|e| panic!("{kind:?}: {e:?}"));
        let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
        assert!(out.warnings.is_empty(), "{kind:?}: {:?}", out.warnings);
        let images = chart_images(&out);
        // Com uma série, 100% empilhado dá 100% em toda categoria: Sul e Norte (Jan e Fev) geram
        // o mesmo SVG, deduplicado pelo conteúdo; Leste (só Jan) continua diferente.
        let expected = if matches!(kind, ChartType::PercentColumn | ChartType::PercentBar | ChartType::PercentArea) { 2 } else { 3 };
        assert_eq!(images.iter().map(|i| &i.0).collect::<std::collections::BTreeSet<_>>().len(), expected, "{kind:?}");
        let doc = ReportCompiler::new(FONTS.clone()).compile(&out).unwrap();
        assert!(doc.to_pdf().unwrap().starts_with(b"%PDF"), "{kind:?}");
    }
}

/// Custo do filtro com `Parent`. Cenário em `NOVA_COST_CASE`: `indexed` (200 linhas de banda ×
/// 20 mil, índice), `evaluated` (o mesmo com "|| false", avaliação linha a linha) e `unique`
/// (20 mil linhas de banda, chave única por linha, limitada a MAX_CHART_VARIANTS). Rode com
/// `NOVA_COST_CASE=unique /usr/bin/time -l cargo test -p nova-engine --release --lib detail_parent_cost -- --ignored --nocapture`.
#[test]
#[ignore]
fn detail_parent_cost() {
    let case = std::env::var("NOVA_COST_CASE").unwrap_or_else(|_| "indexed".into());
    let (bands, rows) = if case == "unique" { (20_000, 20_000) } else { (200, 20_000) };
    let mut regions = DataFrameBuilder::new(vec![("regiao".into(), ColumnKind::Text)]);
    let mut orders = DataFrameBuilder::new(vec![("regiao".into(), ColumnKind::Text), ("mes".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float)]);
    for r in 0..bands {
        regions.push_row(vec![CellValue::Text(format!("R{r}"))]);
    }
    for i in 0..rows {
        orders.push_row(vec![CellValue::Text(format!("R{}", i % bands)), CellValue::Text(format!("M{}", i % 12)), CellValue::Float(i as f64)]);
    }
    let (mut def, _) = detail_chart("column", 0);
    if case == "evaluated" {
        let ElementKind::Chart(c) = &mut def.bands[0].elements[0].kind else { panic!() };
        c.row_filter = "(Fields.regiao == Parent.regiao) || false".into();
    }
    def.bands[0].height = 3.;
    def.bands[0].elements[0].height = 2.;
    let mut ctx = DataContext::default();
    ctx.datasets.insert("Regioes".into(), regions.finish().unwrap());
    ctx.datasets.insert("Pedidos".into(), orders.finish().unwrap());
    let started = std::time::Instant::now();
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    let elapsed = started.elapsed();
    let bytes: usize = out.assets.values().map(Vec::len).sum();
    println!("{case}: {bands} linhas na banda × {rows} linhas no gráfico: {elapsed:?}, {} imagens, {bytes} bytes de SVG, avisos {:?}", out.assets.len(), out.warnings);
}

fn bound_ctx(regions: &[&str]) -> DataContext {
    let mut main = DataFrameBuilder::new(vec![("regiao".into(), ColumnKind::Text), ("grupo".into(), ColumnKind::Text)]);
    for (i, r) in regions.iter().enumerate() {
        main.push_row(vec![CellValue::Text((*r).into()), CellValue::Text(if i < 2 { "g1".into() } else { "g2".into() })]);
    }
    let (_, base) = detail_chart("column", 0);
    let mut ctx = DataContext::default();
    ctx.datasets.insert("Regioes".into(), main.finish().unwrap());
    ctx.datasets.insert("Pedidos".into(), base.datasets["Pedidos"].clone());
    ctx
}

/// Relatório com um gráfico de colunas por mês em `band` (JSON da banda sem elementos).
fn bound_report(band: &str, filter: &str, kind: &str) -> ReportDefinition {
    let json = format!(r##"{{
      "meta": {{ "title": "Vínculo", "paperSize": "A4" }},
      "dataSources": [{{ "id": "ds", "provider": "sqlite", "options": {{"path": "x.db"}},
                        "queries": [{{ "name": "Regioes", "sql": "x" }}, {{ "name": "Pedidos", "sql": "y" }}] }}],
      "groups": [{{ "name": "grupo", "expression": "Fields.grupo" }}],
      "bands": [{{ "type": "detail", "height": 5, "dataSource": "Regioes", "elements": [] }},
        {{ {band}, "elements": [
          {{ "id": "g", "type": "chart", "chartType": "{kind}", "dataSource": "Pedidos", "categoryField": "mes",
             "valueField": "valor", "aggregate": "sum", "dataLabels": true, "rowFilter": {filter},
             "x": 0, "y": 0, "width": 90, "height": 38 }} ]}}]
    }}"##, filter = serde_json::to_string(filter).unwrap());
    ReportDefinition::from_json(&json).unwrap()
}

#[test]
fn indexed_parent_filter_matches_row_by_row_evaluation_with_group_in_a_group_footer() {
    // Fields/Group no filtro são do dataset do gráfico (Sum_valor = 126, limite 2,52); só Parent
    // varia. Rodapé de grupo: Parent = última linha do grupo (g1 → Norte, g2 → Sul).
    let ctx = bound_ctx(&["Sul", "Norte", "Leste", "Sul"]);
    let fast = "Fields.regiao == Parent.regiao && Fields.valor > Group.Sum_valor / 50";
    let slow = format!("({fast}) || false"); // "||" desliga o índice
    let render = |filter: &str| {
        let def = bound_report(r#""type": "groupFooter", "group": "grupo", "height": 40"#, filter, "column");
        def.ensure_valid().unwrap();
        let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
        assert!(out.warnings.is_empty(), "{:?}", out.warnings);
        chart_images(&out).into_iter().map(|i| i.1).collect::<Vec<_>>()
    };
    let (indexed, evaluated) = (render(fast), render(&slow));
    assert_eq!(indexed.len(), 2);
    assert_eq!(indexed, evaluated, "índice e avaliação linha a linha devem dar o mesmo gráfico");
    assert!(indexed[0].contains(">7<") && !indexed[0].contains(">2<"), "Norte: só Jan (7 > 2,52)");
    assert!(indexed[1].contains(">10<") && indexed[1].contains(">5<"), "Sul: Jan e Fev");
}

#[test]
fn parent_outside_detail_or_without_row_warns() {
    let ctx = bound_ctx(&["Sul", "Norte"]);
    let def = bound_report(r#""type": "reportHeader", "height": 40"#, "Fields.regiao == Parent.regiao", "column");
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("fora da banda Detail") && out.warnings[0].contains("primeira"), "{:?}", out.warnings);
    // Sem dataset principal não há linha: aviso de Parent sem linha (o gráfico fica vazio).
    let mut empty = DataContext::default();
    empty.datasets.insert("Pedidos".into(), ctx.datasets["Pedidos"].clone());
    let out = ReportProcessor::new(&def, &empty, None).process().unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("precisa de uma linha de banda")), "{:?}", out.warnings);
    // Campo inexistente na linha da banda.
    let def = bound_report(r#""type": "detail", "height": 40, "dataSource": "Regioes""#, "Fields.regiao == Parent.nao_existe", "column");
    let mut def = def;
    def.bands.remove(0);
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains("Parent.nao_existe não existe"), "{:?}", out.warnings);
}

#[test]
fn error_box_only_in_preview_and_repeated_warnings_are_counted() {
    // Pizza com valor negativo em todas as regiões: o export deixa o espaço vazio e o aviso
    // aparece uma vez, com a contagem; o preview desenha o quadro de erro.
    let mut ctx = bound_ctx(&["Sul", "Norte", "Leste"]);
    let mut orders = DataFrameBuilder::new(vec![("regiao".into(), ColumnKind::Text), ("mes".into(), ColumnKind::Text), ("valor".into(), ColumnKind::Float)]);
    for r in ["Sul", "Norte", "Leste"] {
        orders.push_row(vec![CellValue::Text(r.into()), CellValue::Text("Jan".into()), CellValue::Float(-1.)]);
    }
    ctx.datasets.insert("Pedidos".into(), orders.finish().unwrap());
    let mut def = bound_report(r#""type": "detail", "height": 40, "dataSource": "Regioes""#, "Fields.regiao == Parent.regiao", "pie");
    def.bands.remove(0);
    let export = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert!(chart_images(&export).is_empty(), "export sem quadro de erro");
    assert_eq!(export.warnings.len(), 1, "{:?}", export.warnings);
    assert!(export.warnings[0].starts_with("g: O gráfico de pizza não aceita valores negativos ('Jan'") && export.warnings[0].ends_with("(3 ocorrências)"), "{:?}", export.warnings);
    let doc = ReportCompiler::new(FONTS.clone()).compile(&export).unwrap();
    assert!(doc.to_pdf().unwrap().starts_with(b"%PDF"));
    let preview = ReportProcessor::new(&def, &ctx, None).with_preview(true).process().unwrap();
    let images = chart_images(&preview);
    assert_eq!(images.len(), 3);
    assert!(images[0].1.contains("Não foi possível desenhar o gráfico"));
}

#[test]
fn distinct_parent_variants_are_capped_with_one_counted_warning() {
    let names: Vec<String> = (0..MAX_CHART_VARIANTS + 20).map(|i| format!("R{i}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let ctx = bound_ctx(&refs);
    let mut def = bound_report(r#""type": "detail", "height": 3, "dataSource": "Regioes""#, "Fields.regiao == Parent.regiao", "column");
    def.bands.remove(0);
    def.bands[0].elements[0].height = 2.;
    let out = ReportProcessor::new(&def, &ctx, None).process().unwrap();
    assert_eq!(chart_images(&out).len(), MAX_CHART_VARIANTS);
    assert_eq!(out.warnings.len(), 1, "{:?}", out.warnings);
    assert!(out.warnings[0].contains(&format!("mais de {MAX_CHART_VARIANTS} variações")) && out.warnings[0].ends_with("(20 ocorrências)"), "{:?}", out.warnings);
}
