//! Comandos IPC (camada de apresentação). Apenas traduzem entrada/saída; regras
//! de negócio vivem nos casos de uso.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nova_application::ports::DriverDescriptor;
use nova_application::{AppError, ExportFormat, ParameterValues, PreviewResult, QueryPreview};
use nova_connectors::diag;
use nova_domain::connection::{ConnectionProfile, DatabaseTree};
use nova_domain::report::{ReportDefinition, ValidationIssue};
use nova_engine::render::{ExtraFont, FontFamilyEntry, FontLibrary};
use nova_extensions::{EnvironmentOptions, ExtensionInfo, ExtensionRegistry, ExtensionSettings, ValidationReport};
use serde::Serialize;
use tauri::State;

use crate::AppState;

type Params = HashMap<String, serde_json::Value>;
type CmdResult<T> = Result<T, AppError>;

fn base_dir(report_path: &Option<String>) -> Option<PathBuf> {
    report_path.as_ref().and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
}

/// `Report.FileName`/`Report.FilePath` nas expressões.
fn with_source(mut report: ReportDefinition, report_path: &Option<String>) -> ReportDefinition {
    report.source_path = report_path.as_ref().map(PathBuf::from);
    report
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: &'static str,
    fonts: Vec<String>,
    /// Família e origem (embutida, sistema, projeto, usuário, extensão) para o seletor.
    font_catalog: Vec<FontFamilyEntry>,
    drivers: Vec<DriverDescriptor>,
}

#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        fonts: state.render.compiler().fonts().families(),
        font_catalog: state.render.compiler().fonts().catalog().to_vec(),
        drivers: state.connections.drivers(),
    }
}

// ---- extensões (SRS §5.4) ------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionsSnapshot {
    extensions: Vec<ExtensionInfo>,
    /// Avisos da carga (configuração ilegível, fontes duplicadas ou sem licença).
    warnings: Vec<String>,
    /// Pastas consultadas, na ordem de precedência.
    search_dirs: Vec<String>,
}

fn snapshot(state: &AppState) -> ExtensionsSnapshot {
    let project = state.extension_project.lock().expect("lock").clone();
    let search_dirs = nova_extensions::paths::search_roots("extensions", &[], project.as_deref(), true)
        .into_iter()
        .map(|r| format!("{} ({})", r.dir.display(), r.origin.label()))
        .chain(std::iter::once("(embutidas)".to_string()))
        .collect();
    ExtensionsSnapshot {
        extensions: state.extensions.current().infos(),
        warnings: state.extension_warnings.read().expect("lock").clone(),
        search_dirs,
    }
}

/// Impressão digital das fontes adicionais (origem, nome e tamanho): só reconstrói o catálogo
/// (varredura das fontes do sistema, cara) quando ele muda.
pub(crate) fn fonts_fingerprint(fonts: &[nova_extensions::FontFile]) -> String {
    fonts.iter().map(|f| format!("{}|{}|{}", f.origin, f.name, f.data.len())).collect::<Vec<_>>().join("\n")
}

/// Recarrega extensões e fontes com a mesma composição da CLI. Fontes novas (em `fonts/` ou
/// de uma extensão) entram sem reiniciar: o compilador recebe o catálogo novo.
fn reload(state: &AppState) {
    let project = state.extension_project.lock().expect("lock").clone();
    let env = nova_extensions::load_environment(
        &EnvironmentOptions { explicit_dirs: Vec::new(), project_dir: project, include_user: true },
        env!("CARGO_PKG_VERSION"),
    );
    let mut warnings = env.warnings;
    let print = fonts_fingerprint(&env.fonts);
    let mut current = state.font_fingerprint.lock().expect("lock");
    if *current != print {
        let extra = env.fonts.into_iter().map(|f| ExtraFont { origin: f.origin, name: f.name, data: f.data }).collect();
        let fonts = std::sync::Arc::new(FontLibrary::load_with(true, extra));
        warnings.extend(fonts.warnings().iter().cloned());
        state.render.compiler().replace_fonts(fonts);
        *current = print;
    }
    state.extensions.replace(env.registry);
    *state.extension_warnings.write().expect("lock") = warnings;
}

#[tauri::command]
pub fn list_extensions(state: State<'_, AppState>) -> ExtensionsSnapshot {
    snapshot(&state)
}

/// Recarrega as pastas; `report_path` inclui `<pasta do .nrep>/extensions` e `fonts`.
/// `async`: roda fora da thread da interface (a varredura de fontes pode levar ~1 s).
#[tauri::command(async)]
pub fn reload_extensions(state: State<'_, AppState>, report_path: Option<String>) -> ExtensionsSnapshot {
    *state.extension_project.lock().expect("lock") = base_dir(&report_path);
    reload(&state);
    snapshot(&state)
}

/// Ativa ou desativa por estação (fora do `.nrep`, RF-BC-EXT-03). Mesmo arquivo usado pela CLI.
#[tauri::command(async)]
pub fn set_extension_enabled(state: State<'_, AppState>, id: String, enabled: bool) -> CmdResult<ExtensionsSnapshot> {
    let path = nova_extensions::paths::settings_path()
        .ok_or_else(|| AppError::Invalid("pasta de dados do usuário indisponível".into()))?;
    let (mut settings, _) = ExtensionSettings::load(&path);
    settings.set_enabled(&id, enabled);
    settings.save(&path).map_err(|e| AppError::Invalid(format!("{}: {e}", path.display())))?;
    reload(&state);
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn validate_extension(path: String) -> ValidationReport {
    ExtensionRegistry::validate_dir(Path::new(&path), env!("CARGO_PKG_VERSION"))
}

/// Instala a partir de uma pasta ou `.zip` em `<dados do usuário>/NovaReport/extensions`
/// (valida antes de copiar) e recarrega. RF-BC-EXT-02.
#[tauri::command(async)]
pub fn install_extension(state: State<'_, AppState>, path: String) -> CmdResult<InstallResult> {
    let dest = nova_extensions::paths::user_extensions_dir()
        .ok_or_else(|| AppError::Invalid("pasta de dados do usuário indisponível".into()))?;
    let report = nova_extensions::install::install(Path::new(&path), &dest, env!("CARGO_PKG_VERSION")).map_err(AppError::Invalid)?;
    if report.installed {
        reload(&state);
    }
    Ok(InstallResult { report, snapshot: snapshot(&state) })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    report: nova_extensions::install::InstallReport,
    snapshot: ExtensionsSnapshot,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenedReport {
    report: ReportDefinition,
    issues: Vec<ValidationIssue>,
}

#[tauri::command]
pub fn new_report(state: State<'_, AppState>, title: Option<String>) -> ReportDefinition {
    state.documents.new_report(title.as_deref().unwrap_or("Novo relatório"))
}

#[tauri::command]
pub fn open_report(state: State<'_, AppState>, path: String) -> CmdResult<OpenedReport> {
    let (report, issues) = state.documents.open(Path::new(&path))?;
    Ok(OpenedReport { report, issues })
}

#[tauri::command]
pub async fn save_report(state: State<'_, AppState>, path: String, report: ReportDefinition) -> CmdResult<Vec<ValidationIssue>> {
    state.documents.save(Path::new(&path), &report)
}

#[tauri::command]
pub fn validate_report(state: State<'_, AppState>, report: ReportDefinition) -> Vec<ValidationIssue> {
    state.documents.validate(&report)
}

#[tauri::command]
pub fn check_expression(state: State<'_, AppState>, expression: String) -> Result<(), String> {
    state.documents.check_expression(&expression)
}

/// Executa e compila em thread de bloqueio (a UI nunca trava).
#[tauri::command]
pub async fn render_report_preview(
    state: State<'_, AppState>,
    report: ReportDefinition,
    params: Params,
    report_path: Option<String>,
    refresh: Option<bool>,
) -> CmdResult<PreviewResult> {
    let report = with_source(report, &report_path);
    state.render.preview(&report, &params, base_dir(&report_path), refresh.unwrap_or(false)).await
}

#[tauri::command]
pub async fn export_report(
    state: State<'_, AppState>,
    report: ReportDefinition,
    params: Params,
    report_path: Option<String>,
    format: ExportFormat,
    output_path: String,
) -> CmdResult<usize> {
    let report = with_source(report, &report_path);
    let bytes = state.render.export(&report, &params, base_dir(&report_path), format).await?;
    tokio::fs::write(&output_path, &bytes).await.map_err(|e| AppError::Invalid(format!("{output_path}: {e}")))?;
    Ok(bytes.len())
}

#[tauri::command]
pub fn list_drivers(state: State<'_, AppState>) -> Vec<DriverDescriptor> {
    state.connections.drivers()
}

#[tauri::command]
pub fn list_connections(state: State<'_, AppState>) -> CmdResult<Vec<ConnectionProfile>> {
    state.connections.list()
}

#[tauri::command]
pub async fn save_connection(state: State<'_, AppState>, profile: ConnectionProfile, password: Option<String>) -> CmdResult<()> {
    state.connections.save(profile, password)?;
    state.render.invalidate_cache().await;
    Ok(())
}

#[tauri::command]
pub async fn delete_connection(state: State<'_, AppState>, alias: String) -> CmdResult<()> {
    state.connections.delete(&alias)?;
    state.render.invalidate_cache().await;
    Ok(())
}

/// Executa `fut` cancelável por `request_id` (via [`cancel_connection_test`]). Cancelar descarta
/// o future, o que fecha o socket em andamento.
async fn cancellable<T>(
    state: &AppState,
    request_id: Option<String>,
    fut: impl std::future::Future<Output = CmdResult<T>>,
) -> CmdResult<T> {
    let Some(id) = request_id else {
        return fut.await;
    };
    let cancel = std::sync::Arc::new(tokio::sync::Notify::new());
    state.pending_tests.lock().map_err(|e| AppError::Invalid(e.to_string()))?.insert(id.clone(), cancel.clone());
    let result = tokio::select! {
        r = fut => r,
        _ = cancel.notified() => Err(AppError::Invalid("Teste de conexão cancelado.".into())),
    };
    if let Ok(mut pending) = state.pending_tests.lock() {
        pending.remove(&id);
    }
    result
}

#[tauri::command]
pub async fn test_database_connection(
    state: State<'_, AppState>,
    profile: ConnectionProfile,
    password: Option<String>,
    request_id: Option<String>,
) -> CmdResult<u64> {
    cancellable(&state, request_id, state.connections.test(profile, password)).await
}

/// Relatório do modo diagnóstico: cada etapa da tentativa de conexão com tempos.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDiagnostics {
    ok: bool,
    elapsed_ms: u64,
    error: Option<String>,
    environment: String,
    steps: Vec<diag::DiagStep>,
}

#[tauri::command]
pub async fn diagnose_connection(
    state: State<'_, AppState>,
    profile: ConnectionProfile,
    password: Option<String>,
    request_id: Option<String>,
) -> CmdResult<ConnectionDiagnostics> {
    let environment = format!(
        "NovaReport {} · {}/{}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let start = std::time::Instant::now();
    let summary = describe(&profile);
    // o cancelamento fica dentro da captura: as etapas já registradas são preservadas
    let (result, steps) = diag::capture(async {
        diag::info(summary);
        cancellable(&state, request_id, state.connections.test(profile, password)).await
    })
    .await;
    let mut steps = steps;
    let error = result.as_ref().err().map(AppError::user_message);
    steps.push(diag::DiagStep {
        t_ms: start.elapsed().as_millis() as u64,
        level: if error.is_none() { diag::DiagLevel::Ok } else { diag::DiagLevel::Error },
        message: match &result {
            Ok(ms) => format!("Conexão OK em {ms} ms"),
            Err(e) => format!("Falhou: {}", e.user_message()),
        },
    });
    Ok(ConnectionDiagnostics { ok: error.is_none(), elapsed_ms: start.elapsed().as_millis() as u64, error, environment, steps })
}

/// Resumo do perfil para o diagnóstico (nunca inclui a senha nem a connection string).
fn describe(p: &ConnectionProfile) -> String {
    let mut parts = vec![format!("Driver {:?}", p.provider).to_lowercase(), format!("alias '{}'", p.alias)];
    if let Some(h) = &p.host {
        parts.push(format!("host {h}{}", p.port.map(|x| format!(":{x}")).unwrap_or_default()));
    }
    if let Some(db) = &p.database {
        parts.push(format!("banco {db}"));
    }
    if let Some(u) = &p.username {
        parts.push(format!("usuário {u}"));
    }
    if let Some(path) = &p.path {
        parts.push(format!("caminho {}", path.split('?').next().unwrap_or(path)));
    }
    if p.connection_string.is_some() {
        parts.push("connection string personalizada".into());
    }
    parts.push(format!("TLS {}", if p.use_tls { "exigido" } else { "opcional" }));
    parts.join(" · ")
}

#[tauri::command]
pub fn cancel_connection_test(state: State<'_, AppState>, request_id: String) {
    if let Some(cancel) = state.pending_tests.lock().ok().and_then(|mut p| p.remove(&request_id)) {
        cancel.notify_one();
    }
}

#[tauri::command]
pub async fn fetch_schema_tree(state: State<'_, AppState>, alias: String) -> CmdResult<DatabaseTree> {
    state.connections.schema(&alias).await
}

#[tauri::command]
pub fn select_all_sql(state: State<'_, AppState>, alias: String, schema: Option<String>, table: String) -> CmdResult<String> {
    state.connections.select_all_sql(&alias, schema.as_deref(), &table)
}

#[tauri::command]
pub async fn preview_sql(state: State<'_, AppState>, alias: String, sql: String, params: Option<Params>, limit: Option<usize>) -> CmdResult<QueryPreview> {
    state.connections.preview_sql(&alias, &sql, &params.unwrap_or_default(), limit.unwrap_or(100)).await
}

#[tauri::command]
pub async fn preview_report_query(
    state: State<'_, AppState>,
    report: ReportDefinition,
    query_name: String,
    params: Option<Params>,
    report_path: Option<String>,
    limit: Option<usize>,
) -> CmdResult<QueryPreview> {
    state
        .connections
        .preview_report_query(&report, &query_name, &params.unwrap_or_default(), base_dir(&report_path).as_deref(), limit.unwrap_or(100))
        .await
}

/// Lista de valores de um parâmetro (filtros em cascata), já respeitando `dependsOn`.
#[tauri::command]
pub async fn parameter_values(
    state: State<'_, AppState>,
    report: ReportDefinition,
    name: String,
    params: Option<Params>,
    report_path: Option<String>,
    limit: Option<usize>,
) -> CmdResult<ParameterValues> {
    state
        .connections
        .parameter_values(&report, &name, &params.unwrap_or_default(), base_dir(&report_path).as_deref(), limit.unwrap_or(1000))
        .await
}

/// Lê uma imagem local como `data:` URI (imagens embutidas no `.nrep`).
#[tauri::command]
pub async fn read_file_data_uri(path: String) -> CmdResult<String> {
    use base64::Engine as _;
    const MAX_BYTES: usize = 5 * 1024 * 1024;
    let bytes = tokio::fs::read(&path).await.map_err(|e| AppError::Invalid(format!("{path}: {e}")))?;
    if bytes.len() > MAX_BYTES {
        return Err(AppError::Invalid(format!("{path}: imagem maior que 5 MB; use o tipo Local")));
    }
    let mime = nova_engine::layout::sniff_image_mime(&bytes).ok_or_else(|| AppError::Invalid(format!("{path}: formato de imagem não reconhecido")))?;
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(&bytes)))
}

/// SVG do barcode para o canvas (mesma engine do PDF). `sample` substitui expressões.
#[tauri::command]
pub async fn render_barcode_preview(
    state: State<'_, AppState>,
    element: nova_domain::report::ReportElement,
    sample: Option<String>,
) -> CmdResult<nova_application::BarcodePreview> {
    state.render.barcode_preview(element, sample).await
}
