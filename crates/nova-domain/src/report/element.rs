use serde::{Deserialize, Serialize};

use super::{BarcodeSpec, MatrixSpec};

/// Elemento posicionado dentro de uma banda. Coordenadas e dimensões em milímetros,
/// relativas ao canto superior esquerdo da banda (dentro das margens da página).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportElement {
    pub id: String,
    #[serde(flatten)]
    pub kind: ElementKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub style: Style,
    /// Expressão booleana de visibilidade (ex.: `Fields.valor > 0`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible: Option<String>,
    /// Expressão que retorna a cor do texto (ex.: `IIF(Fields.valor < 0, "#DC2626", "#000000")`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_expression: Option<String>,
    /// Expressão que retorna a cor de fundo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_expression: Option<String>,
    /// Permite que a banda cresça verticalmente para acomodar o texto.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_grow: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ElementKind {
    /// Texto estático. Suporta `{PAGE}` e `{PAGES}` como marcadores.
    Label { text: String },
    /// Expressão Rhai avaliada por linha/grupo.
    #[serde(rename_all = "camelCase")]
    Expression {
        expression: String,
        /// Formato opcional aplicado ao resultado: `currency:BRL`, `number:2`, `date:%d/%m/%Y`, `percent:1`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<String>,
    },
    /// Imagem: caminho relativo ao `.nrep`, absoluto ou `data:` URI.
    Image {
        source: String,
        #[serde(default)]
        fit: ImageFit,
    },
    Line {
        #[serde(default)]
        direction: LineDirection,
    },
    Rectangle {
        #[serde(default)]
        radius: f64,
    },
    /// Tabela com quebra de página dinâmica e cabeçalho repetido.
    Table(TableSpec),
    /// Matriz (cross-tab) com grupos dinâmicos de linha/coluna e totais.
    Matrix(MatrixSpec),
    Chart(ChartSpec),
    /// Código de barras codificado por uma extensão (docs/barcode/SRS.md §5.1).
    Barcode(BarcodeSpec),
}

impl ElementKind {
    /// Query consumida por regiões de dados (tabela/matriz).
    pub fn data_source(&self) -> Option<&str> {
        match self {
            ElementKind::Table(t) => Some(&t.data_source),
            ElementKind::Matrix(m) => Some(&m.data_source),
            ElementKind::Chart(c) => Some(&c.data_source),
            _ => None,
        }
    }

    pub fn is_data_region(&self) -> bool {
        matches!(self, ElementKind::Table(_) | ElementKind::Matrix(_))
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            ElementKind::Label { .. } => "label",
            ElementKind::Expression { .. } => "expression",
            ElementKind::Image { .. } => "image",
            ElementKind::Line { .. } => "line",
            ElementKind::Rectangle { .. } => "rectangle",
            ElementKind::Table(_) => "table",
            ElementKind::Matrix(_) => "matrix",
            ElementKind::Chart(_) => "chart",
            ElementKind::Barcode(_) => "barcode",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChartSpec {
    pub data_source: String,
    pub chart_type: ChartType,
    #[serde(default)]
    pub category_field: String,
    pub value_field: String,
    #[serde(default)]
    pub series_field: String,
    pub aggregate: super::MatrixAggregate,
    /// Níveis internos aos campos de categoria/série originais, de fora para dentro.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub category_levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series_levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_values: Vec<ChartValue>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub value_caption: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub row_filter: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub category_title: String,
    #[serde(default)]
    pub value_title: String,
    #[serde(default)]
    pub data_labels: bool,
    #[serde(default = "yes")]
    pub legend: bool,
}

impl ChartSpec {
    /// Falta a configuração mínima para desenhar (estado normal logo após inserir o gráfico):
    /// consulta, campo de valor, campos dos valores/níveis adicionados, quantidade mínima de
    /// valores do tipo ou a categoria numérica. O preview desenha um aviso no lugar; o PDF bloqueia.
    pub fn is_incomplete(&self) -> bool {
        let blank = |s: &str| s.trim().is_empty();
        let values = 1 + self.additional_values.len();
        blank(&self.data_source)
            || blank(&self.value_field)
            || self.additional_values.iter().any(|v| blank(&v.field))
            || self.category_levels.iter().chain(&self.series_levels).any(|f| blank(f))
            || self.chart_type.value_roles().is_some_and(|roles| values < roles.len())
            || (self.chart_type.numeric_category() && blank(&self.category_field))
    }

    /// Incompleto só porque faltam valores dos papéis fixos do tipo (ex.: ações só com `open`):
    /// a validação mostra `chartValueCount` com a lista de papéis, em vez do aviso genérico.
    pub fn missing_role_values(&self) -> Option<&'static [&'static str]> {
        let roles = self.chart_type.value_roles()?;
        let mut complete = self.clone();
        complete.additional_values.resize(roles.len() - 1, ChartValue { field: "x".into(), aggregate: self.aggregate, caption: String::new() });
        (1 + self.additional_values.len() < roles.len() && !complete.is_incomplete()).then_some(roles)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChartValue {
    pub field: String,
    pub aggregate: super::MatrixAggregate,
    #[serde(default)]
    pub caption: String,
}

/// Tipos de gráfico equivalentes à galeria do SSRS (variações 3D não são suportadas:
/// distorcem a leitura e não têm equivalente determinístico no PDF).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChartType {
    // Colunas e barras
    Column, StackedColumn, PercentColumn,
    Bar, StackedBar, PercentBar,
    // Linhas e áreas
    Line, SmoothLine, SteppedLine, LineMarkers,
    Area, SmoothArea, StackedArea, PercentArea,
    // Formas (uma série; fatias = categorias)
    Pie, ExplodedPie, Doughnut, ExplodedDoughnut, Funnel, Pyramid,
    // Intervalos e estatística
    Range, SmoothRange, RangeColumn, RangeBar, Stock, Candlestick, ErrorBar, BoxPlot,
    // Dispersão (categoria numérica = X)
    Scatter, Bubble,
    // Polares
    Polar, Radar,
}

impl ChartType {
    pub const ALL: [ChartType; 32] = {
        use ChartType::*;
        [Column, StackedColumn, PercentColumn, Bar, StackedBar, PercentBar,
         Line, SmoothLine, SteppedLine, LineMarkers, Area, SmoothArea, StackedArea, PercentArea,
         Pie, ExplodedPie, Doughnut, ExplodedDoughnut, Funnel, Pyramid,
         Range, SmoothRange, RangeColumn, RangeBar, Stock, Candlestick, ErrorBar, BoxPlot,
         Scatter, Bubble, Polar, Radar]
    };

    /// Quantidade fixa de valores por série e o papel de cada um, na ordem dos valores.
    pub fn value_roles(self) -> Option<&'static [&'static str]> {
        use ChartType::*;
        Some(match self {
            Range | SmoothRange | RangeColumn | RangeBar => &["low", "high"],
            Stock | Candlestick => &["open", "high", "low", "close"],
            ErrorBar => &["value", "lower", "upper"],
            BoxPlot => &["sample"],
            Bubble => &["y", "size"],
            _ => return None,
        })
    }

    /// Formas desenham uma única série cujas fatias são as categorias.
    pub fn single_series(self) -> bool {
        use ChartType::*;
        matches!(self, Pie | ExplodedPie | Doughnut | ExplodedDoughnut | Funnel | Pyramid)
    }

    /// A categoria é uma coordenada numérica (X ou ângulo em graus), não um rótulo.
    pub fn numeric_category(self) -> bool {
        matches!(self, ChartType::Scatter | ChartType::Bubble | ChartType::Polar)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ImageFit {
    #[default]
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LineDirection {
    #[default]
    Horizontal,
    Vertical,
    Diagonal,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSpec {
    pub data_source: String,
    pub columns: Vec<TableColumn>,
    #[serde(default = "yes")]
    pub repeat_header: bool,
    #[serde(default = "default_header_bg")]
    pub header_background: String,
    /// Cor das linhas alternadas (zebra), se definida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zebra_background: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableColumn {
    pub header: String,
    pub expression: String,
    /// Largura em milímetros.
    pub width: f64,
    #[serde(default)]
    pub align: Align,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Expressão de rodapé (ex.: `SUM("valor_total")`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub footer: Option<String>,
}

fn yes() -> bool {
    true
}
fn default_header_bg() -> String {
    "#E2E8F0".into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VerticalAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Style {
    pub font_family: String,
    /// Tamanho em pontos tipográficos.
    pub font_size: f64,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    pub align: Align,
    pub vertical_align: VerticalAlign,
    /// Espessura da borda / traço em pontos (0 = sem borda).
    pub border_width: f64,
    pub border_color: String,
    /// Espaçamento interno em milímetros.
    pub padding: f64,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            font_family: "Arial".into(),
            font_size: 10.0,
            bold: false,
            italic: false,
            underline: false,
            color: "#000000".into(),
            background: None,
            align: Align::Left,
            vertical_align: VerticalAlign::Top,
            border_width: 0.0,
            border_color: "#000000".into(),
            padding: 0.0,
        }
    }
}
