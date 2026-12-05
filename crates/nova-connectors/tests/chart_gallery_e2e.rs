//! Galeria de gráficos (`examples/galeria-graficos.nrep`): os 32 tipos e casos de borda com
//! `vendas.db` real. O único aviso esperado é a pizza com valor negativo (caso de borda proposital).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use nova_application::connection_resolver::ConnectionResolver;
use nova_application::{DocumentService, ExportFormat, RenderService};
use nova_connectors::ConnectorRegistry;
use nova_connectors::store::{FsReportRepository, JsonProfileRepository};
use nova_connectors::vault::MemoryVault;
use nova_domain::report::{ChartType, ElementKind};
use nova_engine::render::{FontLibrary, ReportCompiler};

static FONTS: LazyLock<Arc<FontLibrary>> = LazyLock::new(|| Arc::new(FontLibrary::load(false)));

#[tokio::test]
async fn chart_gallery_renders_every_type_with_only_the_expected_warning() {
    let examples = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let profiles = std::env::temp_dir().join(format!("nova_gallery_profiles_{}.json", std::process::id()));
    let resolver = ConnectionResolver::new(Arc::new(JsonProfileRepository::new(profiles)), Arc::new(MemoryVault::default()));
    let render = RenderService::new(Arc::new(ConnectorRegistry::with_builtin_drivers()), resolver, ReportCompiler::new(FONTS.clone()));
    let docs = DocumentService::new(Arc::new(FsReportRepository));

    let (def, issues) = docs.open(&examples.join("galeria-graficos.nrep")).unwrap();
    assert!(issues.is_empty(), "{issues:?}");
    let kinds: std::collections::BTreeSet<String> = def.bands.iter().flat_map(|b| &b.elements)
        .filter_map(|e| match &e.kind { ElementKind::Chart(c) => Some(format!("{:?}", c.chart_type)), _ => None })
        .collect();
    assert_eq!(kinds.len(), ChartType::ALL.len(), "{kinds:?}");

    let base = Some(examples);
    let preview = render.preview(&def, &HashMap::new(), base.clone(), false).await.unwrap();
    assert_eq!(preview.warnings.len(), 1, "{:?}", preview.warnings);
    assert!(preview.warnings[0].starts_with("g31_pie: ") && preview.warnings[0].contains("negativ"), "{:?}", preview.warnings);
    assert_eq!(preview.stats.rows["Pedidos"], 360);
    assert!(preview.page_count >= 8, "páginas: {}", preview.page_count);
    let pdf = render.export(&def, &HashMap::new(), base, ExportFormat::Pdf).await.unwrap();
    assert!(pdf.starts_with(b"%PDF"));
}
