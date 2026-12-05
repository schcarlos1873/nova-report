//! Invariantes do agregado `ReportDefinition`.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{BandType, ElementKind, ImageKind, ReportDefinition, image_ref, sql};
use crate::params::ParamType;

const TOLERANCE_MM: f64 = 0.01;

/// Código do aviso de gráfico incompleto; vira erro na exportação para PDF/Typst.
pub const CHART_INCOMPLETE: &str = "chartIncomplete";
/// Quantidade de valores diferente dos papéis fixos do tipo (aviso quando falta, erro quando sobra).
pub const CHART_VALUE_COUNT: &str = "chartValueCount";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub severity: Severity,
    /// Caminho lógico do problema (ex.: `bands[detail_1].elements[txt_1]`).
    pub path: String,
    /// Mensagem em pt-BR (CLI e fallback da interface).
    pub message: String,
    /// Código estável para tradução na interface (`issue.<code>` no frontend).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// Parâmetros da mensagem traduzida.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub params: std::collections::BTreeMap<String, String>,
}

impl std::fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{:?}] {}: {}", self.severity, self.path, self.message)
    }
}

struct Issues(Vec<ValidationIssue>);

impl Issues {
    fn error_c(&mut self, code: &'static str, params: Vec<(&str, String)>, path: impl Into<String>, msg: impl Into<String>) {
        self.push_c(Severity::Error, code, params, path.into(), msg.into());
    }
    fn warn_c(&mut self, code: &'static str, params: Vec<(&str, String)>, path: impl Into<String>, msg: impl Into<String>) {
        self.push_c(Severity::Warning, code, params, path.into(), msg.into());
    }
    fn push_c(&mut self, severity: Severity, code: &'static str, params: Vec<(&str, String)>, path: String, message: String) {
        let params = params.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        self.0.push(ValidationIssue { severity, path, message, code: Some(code.to_string()), params });
    }
}

/// Nome serializado do tipo de banda (`reportHeader`...), usado como parâmetro traduzível.
fn band_key(bt: super::BandType) -> String {
    serde_json::to_value(bt).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

pub(super) fn validate(def: &ReportDefinition) -> Vec<ValidationIssue> {
    let mut issues = Issues(Vec::new());
    let geo = def.page_geometry();

    if def.meta.title.trim().is_empty() {
        issues.warn_c("noTitle", vec![], "meta.title", "o relatório não possui título");
    }
    if let Some(l) = &def.meta.locale {
        if !matches!(l.to_ascii_lowercase().replace('_', "-").as_str(), "pt-br" | "pt" | "en-us" | "en" | "es-es" | "es") {
            issues.warn_c("unknownLocale", vec![("locale", l.clone())], "meta.locale", format!("idioma '{l}' não suportado: será usado pt-BR"));
        }
    }
    if geo.printable_width() <= 0.0 || geo.printable_height() <= 0.0 {
        issues.error_c("noPrintableArea", vec![], "meta.margins", "as margens não deixam área útil na página");
    }

    // ---- fontes de dados / queries
    let mut query_names = HashSet::new();
    let declared_params: HashSet<&str> = def.parameters.iter().map(|p| p.name.as_str()).collect();
    let mut ds_ids = HashSet::new();
    for ds in &def.data_sources {
        if !ds_ids.insert(ds.id.as_str()) {
            issues.error_c("duplicateDataSource", vec![("id", ds.id.to_string())], format!("dataSources[{}]", ds.id), "id de fonte de dados duplicado");
        }
        if ds.connection_ref.is_none()
            && ds.connection_string_ref.is_none()
            && !ds.options.contains_key("path")
            && !ds.options.contains_key("url")
        {
            issues.warn_c("dataSourceNoConnection", vec![], 
                format!("dataSources[{}]", ds.id),
                "fonte de dados sem connectionRef, connectionStringRef ou options.path/url",
            );
        }
        for q in &ds.queries {
            if !query_names.insert(q.name.as_str()) {
                issues.error_c("duplicateQuery", vec![("name", q.name.to_string())], format!("dataSources[{}].queries[{}]", ds.id, q.name), "nome de query duplicado");
            }
            let qpath = format!("dataSources[{}].queries[{}]", ds.id, q.name);
            if q.is_procedure() {
                if q.procedure.as_deref().unwrap_or("").trim().is_empty() {
                    issues.error_c("procNameRequired", vec![], &qpath, "informe o nome da stored procedure");
                } else if q.effective_sql(ds.provider).is_none() {
                    issues.error_c("procUnsupported", vec![("provider", ds.provider.id().to_string())], &qpath, format!("o provider {} não suporta stored procedures", ds.provider.id()));
                }
                for p in &q.procedure_params {
                    if p.name.trim().is_empty() {
                        issues.error_c("procParamNoName", vec![], &qpath, "parâmetro da procedure sem nome");
                    }
                }
            } else if q.sql.trim().is_empty() {
                issues.error_c("emptyQuery", vec![], &qpath, "query vazia");
            }
            if ds.provider.is_sql() {
                for p in sql::named_parameters(&q.parameter_text()) {
                    if !declared_params.contains(p.as_str()) {
                        issues.error_c("undeclaredQueryParam", vec![("param", p.to_string())], 
                            format!("dataSources[{}].queries[{}]", ds.id, q.name),
                            format!("parâmetro ':{p}' usado na query mas não declarado"),
                        );
                    }
                }
            }
        }
    }

    // ---- parâmetros
    let mut seen_params = HashSet::new();
    for p in &def.parameters {
        if !seen_params.insert(p.name.as_str()) {
            issues.error_c("duplicateParameter", vec![("name", p.name.to_string())], format!("parameters[{}]", p.name), "parâmetro duplicado");
        }
        if !p.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || p.name.is_empty() {
            issues.error_c("invalidParameterName", vec![], format!("parameters[{}]", p.name), "nome deve conter apenas letras, números e _");
        }
        let path = format!("parameters[{}]", p.name);
        if p.multi_value && p.param_type == ParamType::Bool {
            issues.error_c("boolMultiValue", vec![], &path, "parâmetro booleano não pode ter vários valores");
        }
        for d in &p.depends_on {
            if d == &p.name {
                issues.error_c("selfDependency", vec![], &path, "um parâmetro não pode depender de si mesmo");
            } else if !declared_params.contains(d.as_str()) {
                issues.error_c("undeclaredDependency", vec![("name", d.to_string())], &path, format!("dependsOn: parâmetro '{d}' não declarado"));
            }
        }
        if let Some(av) = &p.available_values {
            match def.find_query(&av.query) {
                None => issues.error_c("valuesQueryMissing", vec![("query", av.query.to_string())], &path, format!("availableValues: query '{}' não existe", av.query)),
                Some((ds, q)) => {
                    if av.value_field.trim().is_empty() {
                        issues.error_c("valuesFieldRequired", vec![], &path, "availableValues: informe o campo de valor");
                    }
                    if ds.provider.is_sql() {
                        // a lista só é recarregada quando um parâmetro de `dependsOn` muda
                        for used in sql::named_parameters(&q.parameter_text()) {
                            if used == p.name {
                                issues.error_c("valuesQueryUsesSelf", vec![("query", q.name.to_string())], &path, format!("a query de valores '{}' usa o próprio parâmetro", q.name));
                            } else if !p.depends_on.iter().any(|d| d == &used) {
                                issues.warn_c("valuesQueryMissingDependency", vec![("query", q.name.to_string()), ("param", used.to_string())], &path, format!("a query '{}' usa ':{used}', mas '{used}' não está em dependsOn", q.name));
                            }
                        }
                    }
                }
            }
        } else if !p.depends_on.is_empty() {
            issues.warn_c("dependsOnWithoutValues", vec![], &path, "dependsOn só tem efeito com availableValues");
        }
    }
    if let Some(cycle) = dependency_cycle(&def.parameters) {
        issues.error_c("circularDependency", vec![("cycle", cycle.join(" → "))], "parameters", format!("dependência circular entre parâmetros: {}", cycle.join(" → ")));
    }

    // ---- imagens
    let mut image_names = HashSet::new();
    for img in &def.images {
        let path = format!("images[{}]", img.name);
        if img.name.trim().is_empty() {
            issues.error_c("imageNoName", vec![], &path, "imagem sem nome");
        } else if !image_names.insert(img.name.as_str()) {
            issues.error_c("duplicateImage", vec![], &path, "nome de imagem duplicado");
        }
        match img.kind {
            ImageKind::Database => match (&img.query, &img.field) {
                (Some(q), _) if !query_names.contains(q.as_str()) => issues.error_c("queryMissing", vec![("query", q.to_string())], &path, format!("query '{q}' não existe")),
                (Some(_), Some(f)) if !f.trim().is_empty() => {}
                _ => issues.error_c("imageQueryFieldRequired", vec![], &path, "informe a query e o campo da imagem"),
            },
            _ if img.value.trim().is_empty() => issues.warn_c("imageNoSource", vec![], &path, "imagem sem origem"),
            ImageKind::Embedded if !img.value.starts_with("data:") => issues.error_c("embeddedNotDataUri", vec![], &path, "imagem embutida deve ser uma data URI"),
            ImageKind::Url if !(img.value.starts_with("http://") || img.value.starts_with("https://")) => {
                issues.error_c("urlScheme", vec![], &path, "URL deve começar com http:// ou https://")
            }
            _ => {}
        }
    }

    // ---- grupos
    let group_names: HashSet<&str> = def.groups.iter().map(|g| g.name.as_str()).collect();
    if group_names.len() != def.groups.len() {
        issues.error_c("duplicateGroups", vec![], "groups", "nomes de grupo duplicados");
    }
    if !def.groups.is_empty() && def.band(BandType::Detail).is_none() {
        issues.error_c("groupsNeedDetail", vec![], "groups", "grupos exigem uma banda de detalhe");
    }

    // ---- bandas e elementos
    let mut band_ids = HashSet::new();
    let mut element_ids = HashSet::new();
    for bt in BandType::ALL.into_iter().filter(|b| b.is_singleton()) {
        if def.bands.iter().filter(|b| b.band_type == bt).count() > 1 {
            issues.error_c("bandOnlyOnce", vec![("band", band_key(bt))], "bands", format!("a banda {bt:?} só pode existir uma vez"));
        }
    }
    let mut header_space = 0.0;
    for band in &def.bands {
        let bpath = format!("bands[{}]", band.id);
        if !band_ids.insert(band.id.as_str()) {
            issues.error_c("duplicateBandId", vec![], &bpath, "id de banda duplicado");
        }
        if band.height <= 0.0 {
            issues.error_c("bandHeightPositive", vec![], &bpath, "altura da banda deve ser positiva");
        }
        if matches!(band.band_type, BandType::PageHeader | BandType::PageFooter) {
            header_space += band.height;
        }
        if band.band_type.is_group_band() {
            match &band.group {
                Some(g) if group_names.contains(g.as_str()) => {}
                Some(g) => issues.error_c("groupMissing", vec![("name", g.to_string())], &bpath, format!("grupo '{g}' não existe")),
                None => issues.error_c("groupBandWithoutGroup", vec![], &bpath, "banda de grupo sem grupo associado"),
            }
        }
        if let Some(q) = &band.data_source {
            if !query_names.contains(q.as_str()) {
                issues.error_c("queryMissing", vec![("query", q.to_string())], &bpath, format!("query '{q}' não existe"));
            }
        } else if band.band_type == BandType::Detail && query_names.len() > 1 {
            issues.error_c("detailNeedsDataSource", vec![], &bpath, "banda de detalhe precisa de dataSource quando há várias queries");
        }

        for el in &band.elements {
            let epath = format!("{bpath}.elements[{}]", el.id);
            if el.id.trim().is_empty() {
                issues.error_c("elementNoId", vec![], &epath, "elemento sem id");
            } else if !element_ids.insert(el.id.as_str()) {
                issues.error_c("duplicateElementId", vec![], &epath, "id de elemento duplicado");
            }
            if el.width < 0.0 || el.height < 0.0 {
                issues.error_c("negativeSize", vec![], &epath, "dimensões negativas");
            }
            if el.x < -TOLERANCE_MM || el.y < -TOLERANCE_MM {
                issues.warn_c("elementOutsideBand", vec![], &epath, "elemento posicionado fora da banda (coordenada negativa)");
            }
            if el.x + el.width > geo.printable_width() + TOLERANCE_MM {
                issues.warn_c("elementExceedsWidth", vec![], &epath, "elemento ultrapassa a largura útil da página");
            }
            if el.y + el.height > band.height + TOLERANCE_MM && !el.kind.is_data_region() {
                issues.warn_c("elementExceedsBandHeight", vec![], &epath, "elemento ultrapassa a altura da banda");
            }
            match &el.kind {
                ElementKind::Expression { expression, .. } if expression.trim().is_empty() => {
                    issues.error_c("emptyExpression", vec![], &epath, "expressão vazia");
                }
                ElementKind::Image { source, .. } if source.trim().is_empty() => {
                    issues.warn_c("imageNoSource", vec![], &epath, "imagem sem origem");
                }
                ElementKind::Image { source, .. } => {
                    if let Some(name) = image_ref(source) {
                        if !image_names.contains(name) {
                            issues.error_c("imageResourceMissing", vec![("name", name.to_string())], &epath, format!("imagem '{name}' não existe em images"));
                        }
                    }
                }
                ElementKind::Table(t) => {
                    if !query_names.contains(t.data_source.as_str()) {
                        issues.error_c("tableQueryMissing", vec![("query", t.data_source.to_string())], &epath, format!("query '{}' da tabela não existe", t.data_source));
                    }
                    if t.columns.is_empty() {
                        issues.error_c("tableNoColumns", vec![], &epath, "tabela sem colunas");
                    }
                    let total: f64 = t.columns.iter().map(|c| c.width).sum();
                    if total > geo.printable_width() + TOLERANCE_MM {
                        issues.warn_c("tableColumnsExceedWidth", vec![], &epath, "soma das larguras das colunas excede a largura útil");
                    }
                }
                ElementKind::Matrix(m) => validate_matrix(m, &epath, &query_names, geo.printable_width(), &mut issues),
                ElementKind::Chart(c) => {
                    // Gráfico recém-inserido ou em configuração: não bloqueia o preview
                    // (desenha um aviso no lugar); a exportação para PDF/Typst bloqueia.
                    if let Some(roles) = c.missing_role_values() {
                        // Valor a menos: aviso (não bloqueia o preview), promovido a erro na exportação.
                        issues.warn_c(CHART_VALUE_COUNT, vec![("count", roles.len().to_string()), ("roles", roles.join(", "))], &epath,
                            format!("este tipo de gráfico exige {} valor(es), nesta ordem: {}", roles.len(), roles.join(", ")));
                        continue;
                    }
                    if c.is_incomplete() {
                        issues.warn_c(CHART_INCOMPLETE, vec![], &epath, "gráfico incompleto: selecione a consulta e preencha os campos de categoria e valor");
                        continue;
                    }
                    if !query_names.contains(c.data_source.as_str()) {
                        issues.error_c("chartUnknownSource", vec![("name", c.data_source.clone())], &epath, format!("a consulta '{}' não existe", c.data_source));
                    }
                    let values = 1 + c.additional_values.len();
                    if let Some(roles) = c.chart_type.value_roles() {
                        if values != roles.len() {
                            issues.error_c(CHART_VALUE_COUNT, vec![("count", roles.len().to_string()), ("roles", roles.join(", "))], &epath,
                                format!("este tipo de gráfico exige {} valor(es), nesta ordem: {}", roles.len(), roles.join(", ")));
                        }
                    }
                    if c.chart_type.single_series() && (values > 1 || !c.series_field.trim().is_empty() || !c.series_levels.is_empty()) {
                        issues.error_c("chartSingleSeries", vec![], &epath, "gráficos de forma aceitam um único valor e nenhum grupo de série");
                    }
                    if c.chart_type.numeric_category() && (c.category_field.trim().is_empty() || !c.category_levels.is_empty()) {
                        issues.error_c("chartNumericCategory", vec![], &epath, "informe exatamente um campo de categoria numérico (eixo X ou ângulo)");
                    }
                }
                ElementKind::Barcode(b) => {
                    for (is_error, code, params, msg) in b.structural_issues_coded() {
                        if is_error { issues.error_c(code, params, &epath, msg) } else { issues.warn_c(code, params, &epath, msg) }
                    }
                }
                _ => {}
            }
        }
    }
    if header_space >= geo.printable_height() {
        issues.error_c("noContentSpace", vec![], "bands", "cabeçalho + rodapé de página não deixam espaço para o conteúdo");
    }

    issues.0
}

/// Primeiro ciclo encontrado em `dependsOn` (ex.: `a → b → a`).
fn dependency_cycle(params: &[crate::report::ParameterDef]) -> Option<Vec<String>> {
    use std::collections::HashMap;
    let deps: HashMap<&str, &[String]> = params.iter().map(|p| (p.name.as_str(), p.depends_on.as_slice())).collect();
    // 0 = não visitado, 1 = na pilha, 2 = concluído
    let mut state: HashMap<&str, u8> = HashMap::new();
    fn visit<'a>(n: &'a str, deps: &HashMap<&'a str, &'a [String]>, state: &mut HashMap<&'a str, u8>, stack: &mut Vec<&'a str>) -> Option<Vec<String>> {
        match state.get(n) {
            Some(2) => return None,
            Some(1) => {
                let start = stack.iter().position(|x| *x == n).unwrap_or(0);
                let mut c: Vec<String> = stack[start..].iter().map(|s| s.to_string()).collect();
                c.push(n.to_string());
                return Some(c);
            }
            _ => {}
        }
        state.insert(n, 1);
        stack.push(n);
        for d in deps.get(n).copied().unwrap_or_default() {
            if deps.contains_key(d.as_str()) {
                if let Some(c) = visit(d.as_str(), deps, state, stack) {
                    return Some(c);
                }
            }
        }
        stack.pop();
        state.insert(n, 2);
        None
    }
    let mut stack = Vec::new();
    params.iter().find_map(|p| visit(p.name.as_str(), &deps, &mut state, &mut stack))
}

fn validate_matrix(m: &super::MatrixSpec, path: &str, queries: &HashSet<&str>, printable: f64, issues: &mut Issues) {
    if m.data_source.trim().is_empty() {
        issues.error_c("matrixNoQuery", vec![], path, "matriz sem query (dataSource)");
    } else if !queries.contains(m.data_source.as_str()) {
        issues.error_c("matrixQueryMissing", vec![("query", m.data_source.to_string())], path, format!("query '{}' da matriz não existe", m.data_source));
    }
    if m.values.is_empty() {
        issues.error_c("matrixNoValues", vec![], path, "matriz sem valores (medidas)");
    }
    if m.row_groups.is_empty() && m.column_groups.is_empty() {
        issues.warn_c("matrixNoGroups", vec![], path, "matriz sem grupos de linha nem de coluna: exibirá apenas o total geral");
    }
    let mut names = HashSet::new();
    for g in m.row_groups.iter().chain(&m.column_groups) {
        if g.name.trim().is_empty() {
            issues.error_c("matrixGroupNoName", vec![], path, "grupo da matriz sem nome");
        } else if !names.insert(g.name.as_str()) {
            issues.error_c("matrixDuplicateGroup", vec![("name", g.name.to_string())], path, format!("grupo '{}' duplicado na matriz", g.name));
        }
    }
    for (p, expr) in m.expressions() {
        if expr.trim().is_empty() {
            issues.error_c("emptyExpression", vec![], format!("{path}.{p}"), "expressão vazia");
        }
    }
    if m.row_header_width <= 0.0 || m.values.iter().any(|v| v.width <= 0.0) {
        issues.error_c("matrixWidthsPositive", vec![], path, "larguras da matriz devem ser positivas");
    }
    if m.max_columns == 0 {
        issues.error_c("matrixMaxColumns", vec![], path, "maxColumns deve ser maior que zero");
    }
    if m.static_width() > printable + TOLERANCE_MM {
        issues.warn_c("matrixExceedsWidth", vec![], path, "a matriz excede a largura útil mesmo sem colunas dinâmicas");
    }
}
