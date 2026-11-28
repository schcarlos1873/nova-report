//! Região de dados Matrix (cross-tab dinâmica, no estilo Matrix/Tablix do SSRS).
//!
//! A definição é puramente declarativa: grupos de linha e de coluna (hierárquicos, do mais
//! externo ao mais interno), medidas agregadas por interseção e opções de apresentação.
//! O cálculo acontece no engine; nada aqui depende do resultado dos dados.

use serde::{Deserialize, Serialize};

use super::Align;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixSpec {
    /// Query do relatório que alimenta a matriz.
    pub data_source: String,
    /// Grupos de linha, do mais externo ao mais interno.
    #[serde(default)]
    pub row_groups: Vec<MatrixGroup>,
    /// Grupos de coluna, do mais externo ao mais interno.
    #[serde(default)]
    pub column_groups: Vec<MatrixGroup>,
    /// Medidas calculadas em cada interseção (pelo menos uma).
    #[serde(default)]
    pub values: Vec<MatrixValue>,
    /// Texto da célula de canto (acima dos rótulos dos grupos de linha).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_text: Option<String>,
    /// Largura (mm) de cada coluna de cabeçalho de linha.
    #[serde(default = "default_row_header_width")]
    pub row_header_width: f64,
    #[serde(default = "default_header_bg")]
    pub header_background: String,
    #[serde(default = "default_total_bg")]
    pub total_background: String,
    /// Texto exibido quando a interseção não tem nenhum registro.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub empty_text: String,
    /// Rótulo exibido para valores nulos de um grupo.
    #[serde(default = "default_null_label")]
    pub null_label: String,
    /// Limite de colunas dinâmicas (folhas × medidas). Excedentes são omitidos com aviso.
    #[serde(default = "default_max_columns")]
    pub max_columns: usize,
    #[serde(default = "yes")]
    pub repeat_header: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixGroup {
    pub name: String,
    /// Expressão que define a chave do grupo (ex.: `Fields.regiao`).
    pub expression: String,
    /// Rótulo do grupo (cabeçalho da coluna de linha). Padrão: o nome.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "is_asc")]
    pub sort: SortDirection,
    /// Adiciona um total depois das instâncias deste grupo, no escopo do grupo pai
    /// (no grupo mais externo, é o total geral do eixo).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub total: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub total_label: Option<String>,
}

impl MatrixGroup {
    pub fn display_label(&self) -> &str {
        self.label.as_deref().filter(|l| !l.is_empty()).unwrap_or(&self.name)
    }
    pub fn display_total_label(&self) -> &str {
        self.total_label.as_deref().filter(|l| !l.is_empty()).unwrap_or("Total")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    #[default]
    Asc,
    Desc,
}

fn is_asc(s: &SortDirection) -> bool {
    *s == SortDirection::Asc
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixValue {
    /// Cabeçalho da medida (exibido quando há mais de uma ou nenhum grupo de coluna).
    pub caption: String,
    /// Expressão avaliada por registro (ex.: `Fields.valor`).
    pub expression: String,
    #[serde(default)]
    pub aggregate: MatrixAggregate,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[serde(default = "align_right")]
    pub align: Align,
    /// Largura (mm) da coluna de dados.
    #[serde(default = "default_value_width")]
    pub width: f64,
}

/// Agregação aplicada aos valores da interseção. `count`/`distinctCount` ignoram nulos;
/// as demais exigem valores numéricos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum MatrixAggregate {
    #[default]
    Sum,
    Avg,
    Min,
    Max,
    Count,
    DistinctCount,
}

fn yes() -> bool {
    true
}
fn align_right() -> Align {
    Align::Right
}
fn default_row_header_width() -> f64 {
    35.0
}
fn default_value_width() -> f64 {
    22.0
}
fn default_header_bg() -> String {
    "#E2E8F0".into()
}
fn default_total_bg() -> String {
    "#F1F5F9".into()
}
fn default_null_label() -> String {
    "(vazio)".into()
}
fn default_max_columns() -> usize {
    60
}

impl MatrixSpec {
    /// Largura mínima estimada sem colunas dinâmicas (cabeçalhos de linha + 1 conjunto de medidas).
    pub fn static_width(&self) -> f64 {
        self.row_groups.len() as f64 * self.row_header_width + self.values.iter().map(|v| v.width).sum::<f64>()
    }

    /// Todas as expressões da definição, com um caminho legível para diagnósticos.
    pub fn expressions(&self) -> Vec<(String, &str)> {
        let mut out = Vec::new();
        for g in &self.row_groups {
            out.push((format!("rowGroups[{}]", g.name), g.expression.as_str()));
        }
        for g in &self.column_groups {
            out.push((format!("columnGroups[{}]", g.name), g.expression.as_str()));
        }
        for v in &self.values {
            out.push((format!("values[{}]", v.caption), v.expression.as_str()));
        }
        out
    }
}
