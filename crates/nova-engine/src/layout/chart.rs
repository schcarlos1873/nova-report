//! Gráficos renderizados como SVG determinístico (preview, PDF e CLI usam o mesmo caminho).
//! Categorias e séries seguem a ordem de primeira ocorrência na consulta; categorias
//! numéricas (dispersão, bolhas, polar) são posicionadas pelo próprio valor.
//!
//! O SVG tem a proporção da caixa do elemento (≈ 3,88 unidades por mm), então textos ficam
//! com tamanho físico estável (≈ 8 pt) e legenda, rótulos e área de plotagem se reorganizam
//! conforme a largura e a altura disponíveis. Textos fixos e números seguem `meta.locale`.
use crate::expression::format::{self as fmt, Locale};
use nova_domain::report::{ChartSpec, ChartType, MatrixAggregate};
use polars::prelude::{AnyValue, Column, DataFrame};
use std::collections::BTreeSet;
use std::f64::consts::{PI, TAU};
use std::fmt::Write;

/// Doze cores distintas (Okabe-Ito e Tol): seis para séries, até doze para fatias de formas.
/// Formas com mais de 12 categorias agrupam as menores em "Outros", então nenhuma cor se repete.
const COLORS: [&str; 12] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#7057A3", "#665C32",
    "#E69F00", "#56B4E9", "#882255", "#44AA99", "#A6761D", "#888888",
];
const MAX_SERIES: usize = 6;
const MAX_CATEGORIES: usize = 32;
/// Pontos distintos de X em dispersão/bolhas/polar.
const MAX_POINTS: usize = 1000;
/// Unidades do SVG por milímetro do elemento: 165 mm de largura = 640 unidades.
const UNITS_PER_MM: f64 = 640. / 165.;
/// Largura média estimada de um caractere, em ems (fontes sem serifa da lista do relatório).
const EM: f64 = 0.58;
const FS: f64 = 11.;
const FS_TITLE: f64 = 13.;
const FS_LABEL: f64 = 10.;
const FS_MIN: f64 = 7.;
const ROW: f64 = 15.;
/// Mesma lista de fontes do corpo do relatório (transpilador): o texto do gráfico usa a mesma
/// fonte que o restante da página em cada ambiente (Arial com fontes do sistema, como no app;
/// Libertinus Serif, embutida no motor, quando só há as fontes embutidas).
const FONT: &str = "Arial, Helvetica, 'Liberation Sans', 'DejaVu Sans', 'Libertinus Serif'";

/// Erros de dados do gráfico. `code()` é estável; `to_string()` sai no idioma do relatório.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ChartError {
    MissingField { field: String, source: String },
    ValueCount { roles: &'static [&'static str] },
    TooManyValues,
    SingleSeries,
    NumericCategoryField,
    TooMany { limit: usize, members: Members },
    NotFinite { field: String, row: usize },
    Overflow { field: String },
    Scale,
    NonNumericCategory { value: String },
    NegativeBubble { value: f64 },
    NegativeSlice { kind: ChartType, category: String, value: f64 },
    InvertedRange { category: String, low: f64, high: f64, count: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Members {
    Categories,
    Slices,
    Points,
    SeriesGroups,
}

fn l10n(pt: &'static str, en: &'static str, es: &'static str) -> &'static str {
    match fmt::locale() {
        Locale::PtBr => pt,
        Locale::EnUs => en,
        Locale::EsEs => es,
    }
}

fn role_name(role: &str) -> &'static str {
    match role {
        "low" => l10n("mínimo", "low", "mínimo"),
        "high" => l10n("máximo", "high", "máximo"),
        "open" => l10n("abertura", "open", "apertura"),
        "close" => l10n("fechamento", "close", "cierre"),
        "value" => l10n("valor", "value", "valor"),
        "lower" => l10n("limite inferior", "lower bound", "límite inferior"),
        "upper" => l10n("limite superior", "upper bound", "límite superior"),
        "sample" => l10n("amostras", "samples", "muestras"),
        "y" => l10n("valor Y", "Y value", "valor Y"),
        "size" => l10n("tamanho", "size", "tamaño"),
        _ => "?",
    }
}

fn shape_name(kind: ChartType) -> &'static str {
    use ChartType::*;
    match kind {
        Doughnut | ExplodedDoughnut => l10n("O gráfico de rosca", "The doughnut chart", "El gráfico de anillo"),
        Funnel => l10n("O funil", "The funnel chart", "El embudo"),
        Pyramid => l10n("A pirâmide", "The pyramid chart", "La pirámide"),
        _ => l10n("O gráfico de pizza", "The pie chart", "El gráfico circular"),
    }
}

#[cfg_attr(not(test), allow(dead_code))] // código estável para testes e futura tradução no app
impl ChartError {
    pub(super) fn code(&self) -> &'static str {
        use ChartError::*;
        match self {
            MissingField { .. } => "chartMissingField",
            ValueCount { .. } => "chartValueCount",
            TooManyValues => "chartTooManyValues",
            SingleSeries => "chartSingleSeries",
            NumericCategoryField => "chartNumericCategory",
            TooMany { .. } => "chartTooManyMembers",
            NotFinite { .. } => "chartNotFinite",
            Overflow { .. } => "chartOverflow",
            Scale => "chartScale",
            NonNumericCategory { .. } => "chartNonNumericCategory",
            NegativeBubble { .. } => "chartNegativeBubble",
            NegativeSlice { .. } => "chartNegativeSlice",
            InvertedRange { .. } => "chartInvertedRange",
        }
    }
}

impl std::fmt::Display for ChartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use ChartError::*;
        let loc = fmt::locale();
        let pick = |pt: String, en: String, es: String| match loc {
            Locale::PtBr => pt,
            Locale::EnUs => en,
            Locale::EsEs => es,
        };
        let msg = match self {
            MissingField { field, source } => pick(
                format!("campo '{field}' ausente em '{source}'"),
                format!("field '{field}' not found in '{source}'"),
                format!("campo '{field}' no encontrado en '{source}'"),
            ),
            ValueCount { roles } => {
                let n = roles.len();
                let list = roles.iter().map(|r| role_name(r)).collect::<Vec<_>>().join(", ");
                pick(
                    format!("este tipo exige {n} valor(es): {list}"),
                    format!("this chart type requires {n} value(s): {list}"),
                    format!("este tipo requiere {n} valor(es): {list}"),
                )
            }
            TooManyValues => pick(
                format!("mais de {MAX_SERIES} séries; reduza o número de valores"),
                format!("more than {MAX_SERIES} series; reduce the number of values"),
                format!("más de {MAX_SERIES} series; reduzca el número de valores"),
            ),
            SingleSeries => l10n(
                "gráficos de forma aceitam um único valor e nenhum grupo de série",
                "shape charts accept a single value and no series group",
                "los gráficos de forma aceptan un único valor y ningún grupo de serie",
            )
            .into(),
            NumericCategoryField => l10n(
                "informe exatamente um campo de categoria numérico",
                "set exactly one numeric category field",
                "indique exactamente un campo de categoría numérico",
            )
            .into(),
            TooMany { limit, members } => {
                let what = match members {
                    Members::Categories => l10n("categorias", "categories", "categorías"),
                    Members::Slices => l10n("fatias", "slices", "sectores"),
                    Members::Points => l10n("pontos", "points", "puntos"),
                    Members::SeriesGroups => l10n("grupos de série", "series groups", "grupos de serie"),
                };
                pick(
                    format!("mais de {limit} {what}; filtre a consulta"),
                    format!("more than {limit} {what}; filter the query"),
                    format!("más de {limit} {what}; filtre la consulta"),
                )
            }
            NotFinite { field, row } => pick(
                format!("'{field}': esperado número finito na linha {row}"),
                format!("'{field}': expected a finite number on row {row}"),
                format!("'{field}': se esperaba un número finito en la fila {row}"),
            ),
            Overflow { field } => pick(
                format!("agregação fora da escala numérica: {field}"),
                format!("aggregation out of numeric range: {field}"),
                format!("agregación fuera de la escala numérica: {field}"),
            ),
            Scale => l10n(
                "valores fora da escala numérica do gráfico",
                "values out of the chart's numeric range",
                "valores fuera de la escala numérica del gráfico",
            )
            .into(),
            NonNumericCategory { value } => pick(
                format!("categoria '{value}' não é numérica; este tipo usa a categoria como coordenada"),
                format!("category '{value}' is not numeric; this chart type uses the category as a coordinate"),
                format!("la categoría '{value}' no es numérica; este tipo usa la categoría como coordenada"),
            ),
            NegativeBubble { value } => {
                let v = num(*value);
                pick(
                    format!("tamanho negativo de bolha ({v}) não é representável"),
                    format!("negative bubble size ({v}) cannot be drawn"),
                    format!("tamaño de burbuja negativo ({v}) no representable"),
                )
            }
            NegativeSlice { kind, category, value } => {
                let (chart, v) = (shape_name(*kind), num(*value));
                pick(
                    format!("{chart} não aceita valores negativos ('{category}': {v}); filtre ou revise o valor"),
                    format!("{chart} does not accept negative values ('{category}': {v}); filter or review the value"),
                    format!("{chart} no acepta valores negativos ('{category}': {v}); filtre o revise el valor"),
                )
            }
            InvertedRange { category, low, high, count } => {
                let (l, h) = (num(*low), num(*high));
                pick(
                    format!("máximo menor que o mínimo em '{category}' ({h} < {l}), {count} ocorrência(s); o gráfico aparece invertido"),
                    format!("high below low in '{category}' ({h} < {l}), {count} occurrence(s); the chart is drawn inverted"),
                    format!("máximo menor que el mínimo en '{category}' ({h} < {l}), {count} ocurrencia(s); el gráfico aparece invertido"),
                )
            }
        };
        f.write_str(&msg)
    }
}

struct ChartData {
    categories: Vec<Vec<Option<String>>>,
    series: Vec<String>,
    /// Colunas consecutivas por série: 1, a aridade do tipo ou 6 no box plot
    /// (mín, Q1, mediana, Q3, máx, média).
    stride: usize,
    points: Vec<Vec<Option<f64>>>,
    /// (caminho do grupo de série, índice do valor) de cada série, na ordem de `series`.
    series_keys: Vec<(Vec<Option<String>>, usize)>,
    /// Séries por grupo (quantidade de valores; 1 em tipos de papéis fixos).
    per_group: usize,
    /// Cor de cada série (preenchida em `draw_full`).
    colors: Vec<&'static str>,
    /// Posição de cada categoria na ordem global do dataset do gráfico (cor estável das fatias).
    category_rank: Vec<Option<usize>>,
}

fn no_value() -> &'static str {
    l10n("(sem valor)", "(no value)", "(sin valor)")
}

impl ChartData {
    fn value(&self, category: usize, series: usize, k: usize) -> Option<f64> {
        self.points[category][series * self.stride + k]
    }
    fn category_label(&self, i: usize) -> String {
        let c = &self.categories[i];
        if c.is_empty() {
            return "Total".into();
        }
        c.iter().map(|k| k.as_deref().unwrap_or(no_value())).collect::<Vec<_>>().join(" / ")
    }
}

#[derive(Clone, Default)]
struct Bucket {
    count: usize,
    value: f64,
    distinct: BTreeSet<String>,
    samples: Vec<f64>,
}

/// Mín, Q1, mediana, Q3, máx e média; quartis por interpolação linear (método 7 / Excel QUARTILE.INC).
fn box_stats(samples: &[f64]) -> Vec<Option<f64>> {
    if samples.is_empty() {
        return vec![None; 6];
    }
    let mut s = samples.to_vec();
    s.sort_by(f64::total_cmp);
    let q = |p: f64| {
        let h = (s.len() - 1) as f64 * p;
        let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
        s[lo] + (s[hi] - s[lo]) * (h - lo as f64)
    };
    let mean = s.iter().map(|v| v / s.len() as f64).sum();
    vec![Some(s[0]), Some(q(0.25)), Some(q(0.5)), Some(q(0.75)), Some(s[s.len() - 1]), Some(mean)]
}

fn member<T: PartialEq>(keys: &mut Vec<T>, key: T, limit: usize, members: Members) -> Result<usize, ChartError> {
    if let Some(i) = keys.iter().position(|k| *k == key) {
        return Ok(i);
    }
    if keys.len() >= limit {
        return Err(ChartError::TooMany { limit, members });
    }
    keys.push(key);
    Ok(keys.len() - 1)
}

fn cell(column: &Column, row: usize) -> Result<AnyValue<'_>, ChartError> {
    column.get(row).map_err(|_| ChartError::NotFinite { field: column.name().to_string(), row: row + 1 })
}

fn key(v: AnyValue<'_>) -> Option<String> {
    match v {
        AnyValue::Null => None,
        AnyValue::Float64(n) => Some(n.to_string()),
        AnyValue::Float32(n) => Some(n.to_string()),
        other => Some(other.str_value().into_owned()),
    }
}

/// Mantém irmãos na ordem de chegada, sem separar filhos do mesmo grupo pai.
fn hierarchy_order(paths: &[Vec<Option<String>>]) -> Vec<usize> {
    let mut indices: Vec<_> = (0..paths.len()).collect();
    if paths.first().is_some_and(|p| p.len() > 1) {
        indices.sort_by_cached_key(|&i| {
            (1..=paths[i].len())
                .map(|depth| paths.iter().position(|p| p[..depth] == paths[i][..depth]).unwrap())
                .collect::<Vec<_>>()
        });
    }
    indices
}

fn aggregate(spec: &ChartSpec, df: &DataFrame) -> Result<ChartData, ChartError> {
    use MatrixAggregate::*;
    let field = |name: &str| {
        df.column(name).map_err(|_| ChartError::MissingField { field: name.into(), source: spec.data_source.clone() })
    };
    let levels = |first: &String, rest: &[String]| {
        std::iter::once(first)
            .filter(|name| !name.is_empty())
            .chain(rest)
            .map(|name| field(name))
            .collect::<Result<Vec<_>, _>>()
    };
    let category_fields = levels(&spec.category_field, &spec.category_levels)?;
    let series_fields = levels(&spec.series_field, &spec.series_levels)?;
    let mut measures = vec![(field(&spec.value_field)?, spec.aggregate, &spec.value_caption)];
    for value in &spec.additional_values {
        measures.push((field(&value.field)?, value.aggregate, &value.caption));
    }
    let kind = spec.chart_type;
    let roles = kind.value_roles();
    let is_box = kind == ChartType::BoxPlot;
    if let Some(roles) = roles {
        if roles.len() != measures.len() {
            return Err(ChartError::ValueCount { roles });
        }
    } else if measures.len() > MAX_SERIES {
        return Err(ChartError::TooManyValues);
    }
    if kind.single_series() && (measures.len() > 1 || !series_fields.is_empty()) {
        return Err(ChartError::SingleSeries);
    }
    if kind.numeric_category() && category_fields.len() != 1 {
        return Err(ChartError::NumericCategoryField);
    }
    let group_limit = if roles.is_some() { MAX_SERIES } else { MAX_SERIES / measures.len() };
    let (category_limit, members) = if kind.numeric_category() {
        (MAX_POINTS, Members::Points)
    } else if kind.single_series() {
        // Formas agrupam o excedente em "Outros (N)"; o limite só protege contra consultas enormes.
        (MAX_POINTS, Members::Slices)
    } else {
        (MAX_CATEGORIES, Members::Categories)
    };
    let path = |columns: &[&Column], row| columns.iter().map(|col| cell(col, row).map(key)).collect::<Result<Vec<_>, _>>();
    let mut categories = Vec::new();
    let mut series = Vec::new();
    let mut buckets = Vec::new();
    for row in 0..df.height() {
        let i = member(&mut categories, path(&category_fields, row)?, category_limit, members)?;
        let group = member(&mut series, path(&series_fields, row)?, group_limit, Members::SeriesGroups)?;
        if i == buckets.len() {
            buckets.push(vec![Bucket::default(); group_limit * measures.len()]);
        }
        for (k, &(measure, agg, _)) in measures.iter().enumerate() {
            let bucket = &mut buckets[i][group * measures.len() + k];
            let v = cell(measure, row)?;
            if matches!(v, AnyValue::Null) {
                continue;
            }
            let agg = if is_box { Sum } else { agg };
            match agg {
                Count => {}
                DistinctCount => {
                    if let Some(value) = key(v) {
                        bucket.distinct.insert(value);
                    }
                }
                agg => {
                    let n = v
                        .is_primitive_numeric()
                        .then(|| v.extract::<f64>())
                        .flatten()
                        .filter(|n| n.is_finite())
                        .ok_or_else(|| ChartError::NotFinite { field: measure.name().to_string(), row: row + 1 })?;
                    if is_box {
                        bucket.samples.push(n);
                    }
                    bucket.value = match agg {
                        Min if bucket.count > 0 => bucket.value.min(n),
                        Max if bucket.count > 0 => bucket.value.max(n),
                        Avg | Sum => bucket.value + n,
                        _ => n,
                    };
                    if !bucket.value.is_finite() {
                        return Err(ChartError::Overflow { field: measure.name().to_string() });
                    }
                }
            }
            bucket.count += 1;
        }
    }
    let series_order = hierarchy_order(&series);
    let category_order = hierarchy_order(&categories);
    let columns: Vec<_> = series_order
        .iter()
        .flat_map(|group| group * measures.len()..(group + 1) * measures.len())
        .collect();
    let points = category_order
        .iter()
        .map(|&row| {
            columns
                .iter()
                .flat_map(|&index| {
                    let b = &buckets[row][index];
                    if is_box {
                        return box_stats(&b.samples);
                    }
                    if b.count == 0 {
                        return vec![None];
                    }
                    vec![Some(match measures[index % measures.len()].1 {
                        Count => b.count as f64,
                        DistinctCount => b.distinct.len() as f64,
                        Avg => b.value / b.count as f64,
                        _ => b.value,
                    })]
                })
                .collect()
        })
        .collect();
    let mut labels = Vec::new();
    let mut series_keys = Vec::new();
    let caption = |(col, _, caption): &(&Column, MatrixAggregate, &String)| {
        if caption.is_empty() { col.name().to_string() } else { caption.to_string() }
    };
    for index in series_order {
        let group = &series[index];
        if roles.is_some() {
            let parts: Vec<String> = group.iter().map(|k| k.clone().unwrap_or_else(|| no_value().into())).collect();
            labels.push(if parts.is_empty() { caption(&measures[0]) } else { parts.join(" / ") });
            series_keys.push((group.clone(), 0));
            continue;
        }
        for (k, (col, _, caption)) in measures.iter().enumerate() {
            series_keys.push((group.clone(), k));
            let mut parts: Vec<&str> = group.iter().map(|k| k.as_deref().unwrap_or(no_value())).collect();
            if parts.is_empty() || measures.len() > 1 {
                parts.push(if caption.is_empty() { col.name().as_str() } else { caption.as_str() });
            }
            labels.push(parts.join(" / "));
        }
    }
    Ok(ChartData {
        categories: category_order.into_iter().map(|i| categories[i].clone()).collect(),
        series: labels,
        stride: if is_box { 6 } else { measures.len().min(roles.map_or(1, <[_]>::len)) },
        points,
        series_keys,
        per_group: if roles.is_some() { 1 } else { measures.len() },
        colors: vec![],
        category_rank: vec![],
    })
}

/// Filtro com literais de texto e comentários trocados por espaços, preservando as posições em
/// bytes: a análise estrutural não confunde `"Parent.x"` ou `"a || b"` dentro de um texto.
fn code_only(filter: &str) -> String {
    let mut out = String::with_capacity(filter.len());
    let mut chars = filter.chars().peekable();
    let blank = |out: &mut String, c: char| out.extend(std::iter::repeat_n(' ', c.len_utf8()));
    while let Some(c) = chars.next() {
        match c {
            '"' | '\'' | '`' => {
                blank(&mut out, c);
                while let Some(d) = chars.next() {
                    blank(&mut out, d);
                    if d == '\\' {
                        if let Some(e) = chars.next() {
                            blank(&mut out, e);
                        }
                    } else if d == c {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                blank(&mut out, c);
                for d in chars.by_ref() {
                    if d == '\n' {
                        out.push('\n');
                        break;
                    }
                    blank(&mut out, d);
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                blank(&mut out, c);
                let mut prev = ' ';
                for d in chars.by_ref() {
                    blank(&mut out, d);
                    if prev == '*' && d == '/' {
                        break;
                    }
                    prev = d;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `<root> . <campo>` (espaços permitidos) no início de `s`: devolve o campo e o resto.
fn access<'a>(s: &'a str, root: &str) -> Option<(&'a str, &'a str)> {
    let rest = s.strip_prefix(root)?;
    if rest.chars().next().is_some_and(ident_char) {
        return None;
    }
    let rest = rest.trim_start();
    let rest = rest.strip_prefix("?.").or_else(|| rest.strip_prefix('.'))?.trim_start();
    let end = rest.find(|c: char| !ident_char(c)).unwrap_or(rest.len());
    (end > 0).then(|| (&rest[..end], &rest[end..]))
}

/// Campos de `Parent.<campo>` usados no filtro do gráfico. `None`: o filtro não usa `Parent`;
/// lista vazia: usa `Parent` de outra forma (ex.: `Parent["campo"]`) e depende da linha inteira.
/// Literais de texto e comentários são ignorados; espaços em volta do ponto são aceitos.
pub(super) fn parent_fields(filter: &str) -> Option<Vec<String>> {
    let code = code_only(filter);
    let mut fields = BTreeSet::new();
    let mut found = false;
    for (at, _) in code.match_indices("Parent") {
        let before = code[..at].chars().next_back();
        if before.is_some_and(|c| ident_char(c) || c == '.') || code[at + 6..].starts_with(ident_char) {
            continue;
        }
        found = true;
        match access(&code[at..], "Parent") {
            Some((name, _)) => {
                fields.insert(name.to_string());
            }
            None => return Some(vec![]),
        }
    }
    found.then(|| fields.into_iter().collect())
}

/// Caminho rápido do filtro: conjunção (`&&`) com ao menos um `Fields.x == Parent.y`.
/// O gráfico indexa seu dataset por `x` uma vez; por linha da banda só o subconjunto da chave
/// avalia o `resto` (os demais termos), em vez de todas as linhas do dataset.
#[derive(Debug, PartialEq)]
pub(super) struct FilterPlan {
    /// (campo do gráfico, campo da linha da banda)
    pub keys: Vec<(String, String)>,
    /// Demais termos da conjunção, prontos para avaliar (vazio = nenhum).
    pub rest: String,
}

pub(super) fn plan_filter(filter: &str) -> Option<FilterPlan> {
    let code = code_only(filter);
    let bytes = code.as_bytes();
    let (mut depth, mut start, mut parts) = (0i32, 0usize, vec![]);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth -= 1,
            b'|' | b';' if depth == 0 => return None,
            b'&' if depth == 0 => {
                if bytes.get(i + 1) != Some(&b'&') {
                    return None;
                }
                parts.push((start, i));
                start = i + 2;
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    parts.push((start, bytes.len()));
    let (mut keys, mut rest) = (vec![], vec![]);
    for (a, b) in parts {
        let (masked, original) = (code[a..b].trim(), filter[a..b].trim());
        match equality(masked) {
            Some(pair) => keys.push(pair),
            None if masked.is_empty() => return None,
            None => rest.push(format!("({original})")),
        }
    }
    (!keys.is_empty()).then(|| FilterPlan { keys, rest: rest.join(" && ") })
}

/// `Fields.x == Parent.y` ou `Parent.y == Fields.x`, com parênteses externos opcionais.
fn equality(term: &str) -> Option<(String, String)> {
    let mut t = term.trim();
    while t.starts_with('(') && t.ends_with(')') && balanced(&t[1..t.len() - 1]) {
        t = t[1..t.len() - 1].trim();
    }
    let (left, right) = t.split_once("==")?;
    if right.starts_with('=') || right.contains("==") || left.ends_with(['!', '<', '>', '=']) {
        return None;
    }
    let side = |s: &str, root: &str| access(s.trim(), root).filter(|(_, rest)| rest.trim().is_empty()).map(|(f, _)| f.to_string());
    let (l, r) = (left.trim(), right.trim());
    if let (Some(f), Some(p)) = (side(l, "Fields"), side(r, "Parent")) {
        return Some((f, p));
    }
    side(r, "Fields").zip(side(l, "Parent"))
}

fn balanced(s: &str) -> bool {
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => {}
        }
    }
    depth == 0
}

/// Avisos que não são erro de dados do gráfico (código estável, texto no idioma do relatório).
pub(super) fn notice(code: &str, detail: &str) -> String {
    match (code, fmt::locale()) {
        ("chartParentNoRow", Locale::PtBr) => "Parent no filtro do gráfico precisa de uma linha de banda; o gráfico ficou sem dados (use-o na banda Detail ou de grupo)".into(),
        ("chartParentNoRow", Locale::EnUs) => "Parent in the chart filter needs a band row; the chart has no data (place it in the Detail or a group band)".into(),
        ("chartParentNoRow", Locale::EsEs) => "Parent en el filtro del gráfico necesita una fila de banda; el gráfico quedó sin datos (úselo en la banda Detail o de grupo)".into(),
        ("chartParentOutsideDetail", Locale::PtBr) => format!("Parent no filtro do gráfico fora da banda Detail ou de grupo usa a linha {detail} do relatório"),
        ("chartParentOutsideDetail", Locale::EnUs) => format!("Parent in a chart filter outside the Detail or a group band uses the report's {detail} row"),
        ("chartParentOutsideDetail", Locale::EsEs) => format!("Parent en el filtro del gráfico fuera de la banda Detail o de grupo usa la fila {detail} del informe"),
        ("chartParentField", Locale::PtBr) => format!("Parent.{detail} não existe na linha da banda; o filtro compara com vazio"),
        ("chartParentField", Locale::EnUs) => format!("Parent.{detail} does not exist in the band row; the filter compares with empty"),
        ("chartParentField", Locale::EsEs) => format!("Parent.{detail} no existe en la fila de la banda; el filtro compara con vacío"),
        ("chartTooManyVariants", Locale::PtBr) => format!("mais de {detail} variações do gráfico por Parent; as demais linhas ficam sem gráfico (filtre a banda ou use um gráfico agregado)"),
        ("chartTooManyVariants", Locale::EnUs) => format!("more than {detail} chart variations by Parent; the remaining rows have no chart (filter the band or use an aggregated chart)"),
        ("chartTooManyVariants", Locale::EsEs) => format!("más de {detail} variaciones del gráfico por Parent; las demás filas quedan sin gráfico (filtre la banda o use un gráfico agregado)"),
        _ => detail.to_string(),
    }
}

/// Sufixo de aviso repetido: "(3 ocorrências)".
pub(super) fn occurrences(n: usize) -> String {
    match fmt::locale() {
        Locale::PtBr => format!("({n} ocorrências)"),
        Locale::EnUs => format!("({n} occurrences)"),
        Locale::EsEs => format!("({n} ocurrencias)"),
    }
}

/// "primeira"/"última" para [`notice`] de `chartParentOutsideDetail`.
pub(super) fn which_row(last: bool) -> &'static str {
    if last { l10n("última", "last", "última") } else { l10n("primeira", "first", "primera") }
}

/// Erro do filtro de registros, no idioma do relatório (`detail` vazio = resultado não booleano).
pub(super) fn filter_error(row: usize, detail: &str) -> String {
    if detail.is_empty() {
        return match fmt::locale() {
            Locale::PtBr => format!("filtro, linha {row}: esperado verdadeiro ou falso"),
            Locale::EnUs => format!("filter, row {row}: expected true or false"),
            Locale::EsEs => format!("filtro, fila {row}: se esperaba verdadero o falso"),
        };
    }
    match fmt::locale() {
        Locale::PtBr => format!("filtro, linha {row}: {detail}"),
        Locale::EnUs => format!("filter, row {row}: {detail}"),
        Locale::EsEs => format!("filtro, fila {row}: {detail}"),
    }
}

// ---------------------------------------------------------------------------------------------
// Texto, números e primitivas SVG

fn esc(label: &str) -> String {
    label
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}

/// Largura estimada do texto em unidades do SVG.
fn text_width(label: &str, fs: f64) -> f64 {
    label.chars().count() as f64 * fs * EM
}

/// Texto que cabe em `max_w`; se não couber, corta e termina em "…" (já escapado).
fn fit(label: &str, fs: f64, max_w: f64) -> String {
    let cap = (max_w / (fs * EM) + 1e-6).floor().max(1.) as usize;
    if label.chars().count() <= cap {
        return esc(label);
    }
    let mut short: String = label.chars().take(cap.saturating_sub(1)).collect();
    short.push('…');
    esc(&short)
}

/// Escreve um texto de no máximo `max_w` unidades de largura.
#[allow(clippy::too_many_arguments)]
fn put(svg: &mut String, x: f64, y: f64, label: &str, fs: f64, max_w: f64, anchor: &str, attrs: &str) {
    if label.is_empty() || max_w <= 0. {
        return;
    }
    write!(
        svg,
        "<text x='{x:.2}' y='{y:.2}' font-size='{}' text-anchor='{anchor}'{}{attrs}>{}</text>",
        trim(fs),
        if attrs.is_empty() { "" } else { " " },
        fit(label, fs, max_w)
    )
    .unwrap();
}

fn trim(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn decimal_sep() -> char {
    if fmt::locale() == Locale::EnUs { '.' } else { ',' }
}

/// Número legível e estável no idioma do relatório (sem ruído como 0.30000000000000004).
/// Milhar agrupado a partir de 10 000; ≥ 1 000 sem casas, ≥ 1 com até 2 e abaixo com até 3.
fn num(v: f64) -> String {
    if !v.is_finite() {
        return "–".into();
    }
    let a = v.abs();
    if a < 5e-4 {
        return "0".into();
    }
    if a >= 1e12 {
        return format!("{v:.2e}").replace('.', &decimal_sep().to_string());
    }
    let places = if a >= 1000. { 0 } else if a >= 1. { 2 } else { 3 };
    let s = format!("{v:.places$}");
    let s = if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.') } else { &s };
    if s == "-0" {
        return "0".into();
    }
    let decimals = s.split_once('.').map_or(0, |(_, f)| f.len());
    if a >= 10_000. {
        fmt::number_loc(v, decimals)
    } else {
        s.replace('.', &decimal_sep().to_string())
    }
}

/// Número curto para rótulos que não cabem: 316 mil, 1,9 mi (pt-BR); 316K, 1.9M (en-US).
fn compact(v: f64) -> String {
    let a = v.abs();
    let (div, unit) = if a >= 1e9 {
        (1e9, l10n(" bi", "B", " mil M"))
    } else if a >= 1e6 {
        (1e6, l10n(" mi", "M", " M"))
    } else if a >= 1e3 {
        (1e3, l10n(" mil", "K", " mil"))
    } else {
        return num(v);
    };
    let x = v / div;
    let s = if x.abs() >= 100. { format!("{x:.0}") } else { format!("{x:.1}") };
    let s = s.strip_suffix(".0").unwrap_or(&s);
    format!("{}{unit}", s.replace('.', &decimal_sep().to_string()))
}

/// Rótulo de valor posicionado; `room` é o espaço entre rótulos vizinhos (passo da categoria).
struct Label {
    x: f64,
    y: f64,
    text: String,
    value: Option<f64>,
    anchor: &'static str,
    room: f64,
    attrs: &'static str,
}

impl Label {
    fn new(x: f64, y: f64, text: String, value: Option<f64>, anchor: &'static str, room: f64) -> Self {
        Self { x, y, text, value, anchor, room, attrs: "" }
    }
}

/// Rótulos de uma série em ordem de categoria: usa a forma compacta quando o número inteiro não
/// cabe e, se ainda assim colidirem, mostra um a cada N, sem cortar números.
fn settle(mut labels: Vec<Label>, suffix: &str) -> Vec<Label> {
    let mut worst: f64 = 0.;
    for l in &mut labels {
        if let Some(v) = l.value {
            if text_width(&l.text, FS_LABEL) > l.room {
                l.text = format!("{}{suffix}", compact(v));
            }
        }
        worst = worst.max(text_width(&l.text, FS_LABEL) / l.room.max(1.));
    }
    let every = if worst <= 1.05 { 1 } else { worst.ceil() as usize };
    labels.into_iter().enumerate().filter(|(i, _)| i % every == 0).map(|(_, mut l)| {
        if l.value.is_some() {
            l.room = f64::INFINITY;
        }
        l
    }).collect()
}

fn draw_labels(svg: &mut String, labels: &[Label]) {
    if labels.is_empty() {
        return;
    }
    write!(svg, "<g font-size='{FS_LABEL}'>").unwrap();
    for l in labels {
        let room = if l.room.is_finite() { l.room } else { text_width(&l.text, FS_LABEL) + 1. };
        put(svg, l.x, l.y, &l.text, FS_LABEL, room, l.anchor, l.attrs);
    }
    svg.push_str("</g>");
}

/// Intervalo entre rótulos de marcas lado a lado (eixo horizontal) para não se sobreporem;
/// a grade continua com todas as marcas.
fn tick_every(sc: &Scale, length: f64, suffix: &str) -> usize {
    let w = sc.ticks.iter().map(|&t| text_width(&format!("{}{suffix}", num(t)), FS)).fold(0., f64::max) + 8.;
    let gap = length / (sc.ticks.len().max(2) - 1) as f64;
    (w / gap).ceil().max(1.) as usize
}

/// Percentual com uma casa, no formato do idioma (es-ES separa o símbolo com espaço).
fn pct(v: f64) -> String {
    let n = num((v * 10.).round() / 10.);
    if fmt::locale() == Locale::EsEs { format!("{n} %") } else { format!("{n}%") }
}

/// Escala "redonda" (passos 1, 2, 2,5, 5 × 10ⁿ) que cobre [lo, hi].
struct Scale {
    lo: f64,
    hi: f64,
    ticks: Vec<f64>,
}

fn scale(mut lo: f64, mut hi: f64, target: f64) -> Result<Scale, ChartError> {
    if !(hi - lo).is_finite() {
        return Err(ChartError::Scale);
    }
    if lo == hi {
        let d = if lo == 0. { 1. } else { lo.abs() * 0.1 };
        (lo, hi) = (lo - d, hi + d);
    }
    let raw = (hi - lo) / target.max(1.);
    let mag = 10_f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = mag * [1., 2., 2.5, 5., 10.].into_iter().find(|&n| norm <= n).unwrap_or(10.);
    let (lo, hi) = ((lo / step + 1e-9).floor() * step, (hi / step - 1e-9).ceil() * step);
    let n = ((hi - lo) / step).round().min(20.) as usize;
    Ok(Scale { lo, hi, ticks: (0..=n).map(|k| lo + k as f64 * step).collect() })
}

impl Scale {
    fn t(&self, v: f64) -> f64 {
        (v - self.lo) / (self.hi - self.lo)
    }
}

/// Quantidade de marcas pelo comprimento do eixo (≈ uma a cada 40 unidades, entre 2 e 6).
fn tick_target(length: f64) -> f64 {
    (length / 40.).clamp(2., 6.)
}

#[derive(Clone, Copy, PartialEq)]
enum Curve {
    Straight,
    Smooth,
    Stepped,
}

/// Caminho por pontos; `smooth` usa Catmull-Rom convertido em Bézier cúbica.
fn path(curve: Curve, pts: &[(f64, f64)]) -> String {
    let mut d = String::new();
    for (i, &(x, y)) in pts.iter().enumerate() {
        if i == 0 {
            write!(d, "M{x:.2} {y:.2}").unwrap();
            continue;
        }
        match curve {
            Curve::Straight => write!(d, " L{x:.2} {y:.2}").unwrap(),
            Curve::Stepped => write!(d, " H{x:.2} V{y:.2}").unwrap(),
            Curve::Smooth => {
                let p0 = pts[i.saturating_sub(2)];
                let p1 = pts[i - 1];
                let p3 = pts[(i + 1).min(pts.len() - 1)];
                let c1 = (p1.0 + (x - p0.0) / 6., p1.1 + (y - p0.1) / 6.);
                let c2 = (x - (p3.0 - p1.0) / 6., y - (p3.1 - p1.1) / 6.);
                write!(d, " C{:.2} {:.2} {:.2} {:.2} {x:.2} {y:.2}", c1.0, c1.1, c2.0, c2.1).unwrap();
            }
        }
    }
    d
}

/// Trechos contíguos sem valor ausente (lacunas não são interpoladas nem viram zero).
fn runs<T: Copy>(items: &[Option<T>]) -> Vec<Vec<(usize, T)>> {
    let mut out: Vec<Vec<(usize, T)>> = vec![];
    let mut open = false;
    for (i, item) in items.iter().enumerate() {
        match item {
            Some(v) if open => out.last_mut().unwrap().push((i, *v)),
            Some(v) => {
                out.push(vec![(i, *v)]);
                open = true;
            }
            None => open = false,
        }
    }
    out
}

fn marker(svg: &mut String, x: f64, y: f64, r: f64, color: &str) {
    write!(svg, "<circle cx='{x:.2}' cy='{y:.2}' r='{r:.2}' fill='{color}'/>").unwrap();
}

fn line(svg: &mut String, a: (f64, f64), b: (f64, f64), color: &str, width: f64) {
    write!(svg, "<path d='M{:.2} {:.2} L{:.2} {:.2}' stroke='{color}' stroke-width='{width}'/>", a.0, a.1, b.0, b.1).unwrap();
}

fn rect(svg: &mut String, a: (f64, f64), b: (f64, f64), attrs: &str) {
    write!(
        svg,
        "<rect x='{:.2}' y='{:.2}' width='{:.2}' height='{:.2}' {attrs}/>",
        a.0.min(b.0),
        a.1.min(b.1),
        (a.0 - b.0).abs(),
        (a.1 - b.1).abs()
    )
    .unwrap();
}

/// Dimensões do SVG com a proporção da caixa do elemento.
fn canvas(width_mm: f64, height_mm: f64) -> (f64, f64) {
    if width_mm > 0. && height_mm > 0. {
        ((width_mm * UNITS_PER_MM).max(150.), (height_mm * UNITS_PER_MM).max(100.))
    } else {
        (640., 345.)
    }
}

fn open_svg(w: f64, h: f64) -> String {
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w:.0}' height='{h:.0}' viewBox='0 0 {w:.2} {h:.2}'>\
         <g font-family=\"{FONT}\" font-size='{FS}' fill='#223'>"
    )
}

/// Quadro tracejado desenhado no lugar de um gráfico ainda não configurado (só no preview:
/// a exportação para PDF/Typst é bloqueada pela validação). Proporção da caixa do elemento.
pub(super) fn placeholder(spec: &ChartSpec, width_mm: f64, height_mm: f64) -> String {
    let (w, h) = canvas(width_mm, height_mm);
    let mut svg = frame(w, h, "#F8FAFC", "#94A3B8");
    let title = if spec.title.trim().is_empty() { l10n("Gráfico", "Chart", "Gráfico") } else { spec.title.as_str() };
    let (cx, cy) = (w / 2., h / 2.);
    put(&mut svg, cx, cy - 6., title, FS_TITLE, w - 24., "middle", "font-weight='bold'");
    // Só faltam valores dos papéis fixos: diz quais (ex.: abertura, máximo, mínimo, fechamento).
    let hint = match spec.missing_role_values() {
        Some(roles) => ChartError::ValueCount { roles }.to_string(),
        None => l10n(
            "Configure o gráfico: consulta, categoria e valor",
            "Set up the chart: query, category and value",
            "Configure el gráfico: consulta, categoría y valor",
        )
        .to_string(),
    };
    wrap(&mut svg, cx, cy + 14., &hint, FS, w - 24., 3, "middle");
    svg.push_str("</g></svg>");
    svg
}

/// Quadro de erro de dados: o gráfico não é desenhável e a mensagem (no idioma do relatório)
/// aparece no lugar, no preview e no PDF, além do aviso do render.
pub(super) fn error_box(spec: &ChartSpec, width_mm: f64, height_mm: f64, message: &str) -> String {
    let (w, h) = canvas(width_mm, height_mm);
    let mut svg = frame(w, h, "#FEF2F2", "#DC2626");
    let mut y = 22.;
    if !spec.title.trim().is_empty() {
        put(&mut svg, 14., y, &spec.title, FS_TITLE, w - 28., "start", "font-weight='bold'");
        y += 20.;
    }
    let head = l10n("Não foi possível desenhar o gráfico", "The chart could not be drawn", "No fue posible dibujar el gráfico");
    put(&mut svg, 14., y, head, FS, w - 28., "start", "fill='#991B1B' font-weight='bold'");
    let lines = (((h - y - 10.) / (FS + 3.)).floor() as usize).max(1);
    wrap(&mut svg, 14., y + FS + 5., message, FS, w - 28., lines, "start");
    svg.push_str("</g></svg>");
    svg
}

fn frame(w: f64, h: f64, fill: &str, stroke: &str) -> String {
    let mut svg = open_svg(w, h);
    write!(
        svg,
        "<rect x='3' y='3' width='{:.2}' height='{:.2}' rx='6' fill='{fill}' stroke='{stroke}' stroke-width='2' stroke-dasharray='10 7'/>",
        w - 6.,
        h - 6.
    )
    .unwrap();
    svg
}

/// Quebra por palavras em até `max_lines` linhas; a última termina em "…" se sobrar texto.
#[allow(clippy::too_many_arguments)]
fn wrap(svg: &mut String, x: f64, y: f64, text: &str, fs: f64, max_w: f64, max_lines: usize, anchor: &str) {
    let cap = ((max_w / (fs * EM)).floor() as usize).max(4);
    let mut lines: Vec<String> = vec![];
    let mut current = String::new();
    for word in text.split_whitespace() {
        let next = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
        if next.chars().count() > cap && !current.is_empty() {
            lines.push(std::mem::replace(&mut current, word.to_string()));
        } else {
            current = next;
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    let overflow = lines.len() > max_lines;
    lines.truncate(max_lines);
    if overflow {
        if let Some(last) = lines.last_mut() {
            last.push_str(" …");
        }
    }
    for (k, l) in lines.iter().enumerate() {
        put(svg, x, y + k as f64 * (fs + 3.), l, fs, max_w, anchor, "");
    }
}

// ---------------------------------------------------------------------------------------------
// Legenda

/// Grade de legenda: abaixo do gráfico (várias colunas) ou à direita (uma coluna).
struct Legend {
    x: f64,
    y: f64,
    cols: usize,
    col_w: f64,
    capacity: usize,
    /// Espaço consumido: altura (abaixo) ou largura (à direita).
    used: f64,
}

fn widest(names: &[String], fs: f64) -> f64 {
    names.iter().map(|s| text_width(s, fs)).fold(0., f64::max)
}

fn legend_below(names: &[String], x0: f64, x1: f64, bottom: f64, max_h: f64) -> Legend {
    let n = names.len().max(1);
    let avail = (x1 - x0).max(20.);
    let col_w = (widest(names, FS) + 24.).min(avail).max(avail.min(48.));
    let cols = ((avail / col_w).floor() as usize).clamp(1, n);
    let rows = n.div_ceil(cols).min(((max_h / ROW).floor() as usize).max(1));
    let used_w = cols as f64 * col_w;
    Legend {
        x: x0 + (avail - used_w) / 2.,
        y: bottom - rows as f64 * ROW,
        cols,
        col_w,
        capacity: rows * cols,
        used: rows as f64 * ROW + 4.,
    }
}

fn legend_side(names: &[String], x1: f64, y0: f64, y1: f64, max_w: f64) -> Legend {
    let col_w = (widest(names, FS) + 24.).min(max_w).max(40.);
    let capacity = (((y1 - y0) / ROW).floor() as usize).max(1);
    let rows = names.len().min(capacity);
    Legend {
        x: x1 - col_w,
        y: y0 + ((y1 - y0) - rows as f64 * ROW).max(0.) / 2.,
        cols: 1,
        col_w,
        capacity,
        used: col_w + 8.,
    }
}

/// Desenha a legenda; o que não cabe vira "+N" na última posição.
fn draw_legend(svg: &mut String, names: &[String], colors: &[&str], lg: &Legend) {
    let n = names.len();
    let shown = if n > lg.capacity { lg.capacity.saturating_sub(1) } else { n };
    let slot = |k: usize| (lg.x + (k % lg.cols) as f64 * lg.col_w, lg.y + (k / lg.cols) as f64 * ROW);
    for (k, name) in names.iter().take(shown).enumerate() {
        let (x, y) = slot(k);
        write!(svg, "<rect x='{x:.2}' y='{:.2}' width='10' height='10' fill='{}'/>", y + 2.5, colors.get(k).copied().unwrap_or(COLORS[k % COLORS.len()])).unwrap();
        put(svg, x + 14., y + 11.5, name, FS, lg.col_w - 18., "start", "");
    }
    if shown < n {
        let (x, y) = slot(shown);
        put(svg, x, y + 11.5, &format!("+{}", n - shown), FS, lg.col_w, "start", "fill='#475569'");
    }
}

// ---------------------------------------------------------------------------------------------
// Desenho

/// Caminhos distintos que definem a cor, na ordem global do dataset completo do gráfico: grupos
/// de série ou, nas formas, categorias. Com filtro (ex.: `Parent` na Detail), cada variação usa
/// essa ordem, então a mesma série/categoria mantém a cor em todas as linhas da banda.
/// `None` sem campos de grupo ou com valores demais.
pub(super) fn palette_keys(spec: &ChartSpec, df: &DataFrame) -> Option<Vec<Vec<Option<String>>>> {
    let (first, rest) = if spec.chart_type.single_series() { (&spec.category_field, &spec.category_levels) } else { (&spec.series_field, &spec.series_levels) };
    let columns: Vec<&Column> = std::iter::once(first).filter(|f| !f.is_empty()).chain(rest).map(|f| df.column(f).ok()).collect::<Option<_>>()?;
    if columns.is_empty() {
        return None;
    }
    let mut paths: Vec<Vec<Option<String>>> = vec![];
    let mut seen = std::collections::HashSet::new();
    for row in 0..df.height() {
        let path: Vec<Option<String>> = columns.iter().map(|c| c.get(row).ok().map(key).flatten()).collect();
        if seen.insert(path.clone()) {
            if paths.len() >= MAX_POINTS {
                return None;
            }
            paths.push(path);
        }
    }
    let order = hierarchy_order(&paths);
    Some(order.into_iter().map(|i| paths[i].clone()).collect())
}

/// Cores sem repetição: cada item pede `preferred % 12`; se já usada no gráfico, a próxima livre.
fn resolve_colors(preferred: &[usize]) -> Vec<&'static str> {
    let mut used = [false; COLORS.len()];
    preferred
        .iter()
        .map(|&p| {
            let mut c = p % COLORS.len();
            if used.iter().all(|&u| u) {
                return COLORS[c];
            }
            while used[c] {
                c = (c + 1) % COLORS.len();
            }
            used[c] = true;
            COLORS[c]
        })
        .collect()
}

/// Desenha o gráfico com a proporção de `width_mm` × `height_mm` (0 = proporção padrão).
#[cfg(test)]
pub(super) fn draw(spec: &ChartSpec, df: &DataFrame, width_mm: f64, height_mm: f64) -> Result<String, ChartError> {
    draw_full(spec, df, width_mm, height_mm, None).map(|(svg, _)| svg)
}

/// Desenha o gráfico e devolve também avisos não fatais (ex.: máximo menor que o mínimo).
/// `palette`: ordem global de [`palette_keys`] para cores estáveis entre variações filtradas.
pub(super) fn draw_full(
    spec: &ChartSpec,
    df: &DataFrame,
    width_mm: f64,
    height_mm: f64,
    palette: Option<&[Vec<Option<String>>]>,
) -> Result<(String, Vec<ChartError>), ChartError> {
    use ChartType::*;
    let mut data = aggregate(spec, df)?;
    let rank = |path: &Vec<Option<String>>| palette.and_then(|p| p.iter().position(|q| q == path));
    data.category_rank = data.categories.iter().map(rank).collect();
    let preferred: Vec<usize> = data.series_keys.iter().enumerate()
        .map(|(j, (path, k))| rank(path).map_or(j, |p| p * data.per_group + k))
        .collect();
    data.colors = resolve_colors(&preferred);
    let notes = inverted_ranges(spec, &data).into_iter().collect();
    let (w, h) = canvas(width_mm, height_mm);
    let mut svg = open_svg(w, h);
    let mut top = 6.;
    if !spec.title.trim().is_empty() {
        let fs = ((w - 16.) / (spec.title.chars().count().max(1) as f64 * EM)).clamp(10., FS_TITLE);
        put(&mut svg, 8., 17., &spec.title, fs, w - 16., "start", "font-weight='bold'");
        top = 26.;
    }
    if data.points.iter().flatten().all(Option::is_none) {
        no_data(&mut svg, w, top, h);
    } else {
        let area = Bounds { w, h, top };
        match spec.chart_type {
            Pie | ExplodedPie | Doughnut | ExplodedDoughnut => draw_pie(&mut svg, spec, &data, area)?,
            Funnel | Pyramid => draw_funnel(&mut svg, spec, &data, area)?,
            Polar | Radar => draw_polar(&mut svg, spec, &data, area)?,
            Scatter | Bubble => draw_scatter(&mut svg, spec, &data, area)?,
            _ => draw_cartesian(&mut svg, spec, &data, area)?,
        }
    }
    svg.push_str("</g></svg>");
    Ok((svg, notes))
}

/// Intervalo, ações e candlestick com máximo menor que o mínimo: desenham invertido; aviso
/// com a primeira categoria e a quantidade de ocorrências.
fn inverted_ranges(spec: &ChartSpec, data: &ChartData) -> Option<ChartError> {
    use ChartType::*;
    let (lo, hi) = match spec.chart_type {
        Range | SmoothRange | RangeColumn | RangeBar => (0, 1),
        Stock | Candlestick => (2, 1),
        _ => return None,
    };
    let mut found: Option<(String, f64, f64)> = None;
    let mut count = 0;
    for i in 0..data.categories.len() {
        for j in 0..data.series.len() {
            if let (Some(l), Some(h)) = (data.value(i, j, lo), data.value(i, j, hi)) {
                if h < l {
                    count += 1;
                    found.get_or_insert((data.category_label(i), l, h));
                }
            }
        }
    }
    found.map(|(category, low, high)| ChartError::InvertedRange { category, low, high, count })
}

#[derive(Clone, Copy)]
struct Bounds {
    w: f64,
    h: f64,
    /// Primeira coordenada livre abaixo do título.
    top: f64,
}

fn no_data(svg: &mut String, w: f64, top: f64, h: f64) {
    put(svg, w / 2., (top + h) / 2., l10n("Sem dados", "No data", "Sin datos"), 12., w - 16., "middle", "fill='#64748B'");
}

/// Legenda de séries abaixo do gráfico; devolve o novo limite inferior livre.
fn series_legend(svg: &mut String, spec: &ChartSpec, names: &[String], colors: &[&str], a: Bounds, bottom: f64) -> f64 {
    if !spec.legend || names.is_empty() {
        return bottom;
    }
    let lg = legend_below(names, 8., a.w - 8., bottom, ((a.h - a.top) * 0.3).max(ROW));
    draw_legend(svg, names, colors, &lg);
    bottom - lg.used
}

/// Rótulo de categoria do eixo: reduz a fonte até `FS_MIN` para caber inteiro; se ainda não
/// couber, corta com "…" no espaço da própria categoria (todas continuam identificadas). Só
/// quando nem 6 caracteres cabem no passo mostra uma categoria a cada N. Devolve
/// (fonte, intervalo, largura máxima de cada rótulo), sempre dentro da área do eixo.
fn category_font(labels: &[String], step: f64, n: usize) -> (f64, usize, f64) {
    const MIN_CHARS: f64 = 6.;
    let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(1) as f64;
    let room = step * 0.94;
    let fs = (room / (longest * EM)).min(FS);
    if fs >= FS_MIN {
        return (fs, 1, room);
    }
    let shortest_cut = MIN_CHARS.min(longest) * EM * FS_MIN;
    let every = ((shortest_cut / room).ceil().max(1.) as usize).min(n.max(1));
    (FS_MIN, every, (step * every as f64 * 0.94).min(step * n as f64))
}

#[allow(clippy::too_many_lines)]
fn draw_cartesian(svg: &mut String, spec: &ChartSpec, data: &ChartData, a: Bounds) -> Result<(), ChartError> {
    use ChartType::*;
    let kind = spec.chart_type;
    let horizontal = matches!(kind, Bar | StackedBar | PercentBar | RangeBar);
    let stacked = matches!(kind, StackedColumn | StackedBar | StackedArea);
    let percent = matches!(kind, PercentColumn | PercentBar | PercentArea);
    let columns = matches!(kind, Column | StackedColumn | PercentColumn | Bar | StackedBar | PercentBar | RangeColumn | RangeBar);
    let range = matches!(kind, Range | SmoothRange | RangeColumn | RangeBar);
    let area = matches!(kind, Area | SmoothArea | StackedArea | PercentArea);
    let glyph = matches!(kind, Stock | Candlestick | ErrorBar | BoxPlot);
    let (n, s) = (data.categories.len(), data.series.len());

    // (base, topo, valor exibido) por categoria e série, no espaço de valores.
    let mut spans = vec![vec![None::<(f64, f64, f64)>; s]; n];
    for (i, row) in spans.iter_mut().enumerate() {
        let total: f64 = (0..s).filter_map(|j| data.value(i, j, 0)).map(f64::abs).sum();
        let (mut pos, mut neg) = (0., 0.);
        for (j, span) in row.iter_mut().enumerate() {
            let v = data.value(i, j, 0);
            *span = if range {
                data.value(i, j, 1).zip(v).map(|(hi, lo)| (lo, hi, hi))
            } else if stacked || percent {
                let raw = v.unwrap_or(0.);
                let shown = if percent && total > 0. { raw / total * 100. } else { raw };
                let acc = if shown < 0. { &mut neg } else { &mut pos };
                let base = *acc;
                *acc += shown;
                // Áreas empilhadas tratam ausência como zero para manter a pilha contínua.
                (v.is_some() || area).then_some((base, *acc, shown))
            } else {
                v.map(|v| (0., v, v))
            };
        }
    }
    let mut values: Vec<f64> = if glyph {
        data.points.iter().flatten().flatten().copied().collect()
    } else {
        spans.iter().flatten().flatten().flat_map(|&(a, b, _)| [a, b]).collect()
    };
    if columns && !range || area {
        values.push(0.);
    }
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &v| (lo.min(v), hi.max(v)));
    let suffix = if percent { if fmt::locale() == Locale::EsEs { " %" } else { "%" } } else { "" };
    let cat_labels: Vec<String> = (0..n).map(|i| data.category_label(i)).collect();
    let levels = data.categories.first().map_or(1, Vec::len).max(1);

    // Moldura: legenda, títulos dos eixos, rótulos de eixo e folga para rótulos de valor.
    let mut bottom = series_legend(svg, spec, &data.series, &data.colors, a, a.h - 4.);
    let (top_title, bottom_title) = if horizontal { (&spec.category_title, &spec.value_title) } else { (&spec.value_title, &spec.category_title) };
    let mut top = a.top;
    if !top_title.trim().is_empty() {
        put(svg, 8., top + 10., top_title, FS, a.w - 16., "start", "fill='#475569'");
        top += 15.;
    }
    if !bottom_title.trim().is_empty() {
        bottom -= 15.;
    }
    let label_room = if spec.data_labels && !horizontal { FS_LABEL + 6. } else { 6. };
    let plot_top = top + label_room;
    let plot_bottom = if horizontal { bottom - 16. } else { bottom - 15. * levels as f64 - 3. };
    let sc = scale(lo, hi, tick_target(if horizontal { a.w * 0.6 } else { plot_bottom - plot_top }))?;
    let tick_labels: Vec<String> = sc.ticks.iter().map(|&t| format!("{}{suffix}", num(t))).collect();
    let (left, right) = if horizontal {
        let label_w = (widest(&cat_labels, FS) + 4.).min(a.w * 0.35).max(24.);
        let value_w = if spec.data_labels {
            let longest = spans.iter().flatten().flatten().map(|&(_, _, v)| text_width(&format!("{}{suffix}", num(v)), FS_LABEL)).fold(0., f64::max);
            (longest + 6.).min(a.w * 0.15)
        } else {
            0.
        };
        let last_tick = tick_labels.last().map_or(0., |l| text_width(l, FS) / 2.);
        (8. + label_w + 6., a.w - 8. - value_w.max(last_tick))
    } else {
        (8. + widest(&tick_labels, FS).max(10.) + 6., a.w - 12.)
    };
    if right - left < 20. || plot_bottom - plot_top < 20. {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    if !bottom_title.trim().is_empty() {
        put(svg, left, bottom + 11., bottom_title, FS, a.w - left - 8., "start", "fill='#475569'");
    }

    let (cat0, cat1) = if horizontal { (plot_top, plot_bottom) } else { (left, right) };
    let step = (cat1 - cat0) / n as f64;
    let center = |i: usize| cat0 + (i as f64 + 0.5) * step;
    let val = |v: f64| if horizontal { left + sc.t(v) * (right - left) } else { plot_bottom - sc.t(v) * (plot_bottom - plot_top) };
    let pt = |c: f64, v: f64| if horizontal { (v, c) } else { (c, v) };

    // Grade, eixos e rótulos de escala.
    let anchor = val(if sc.lo <= 0. && sc.hi >= 0. { 0. } else { sc.lo });
    for &tick in &sc.ticks {
        let p = val(tick);
        line(svg, pt(cat0, p), pt(cat1, p), "#e3e8ee", 1.);
    }
    write!(
        svg,
        "<path d='{}' fill='none' stroke='#667788'/>",
        if horizontal {
            format!("M{left:.2} {plot_top:.2}V{plot_bottom:.2} M{anchor:.2} {plot_top:.2}V{plot_bottom:.2}")
        } else {
            format!("M{left:.2} {plot_top:.2}V{plot_bottom:.2} M{left:.2} {anchor:.2}H{right:.2}")
        }
    )
    .unwrap();
    let every = if horizontal { tick_every(&sc, right - left, suffix) } else { 1 };
    for (k, (&tick, label)) in sc.ticks.iter().zip(&tick_labels).enumerate() {
        if horizontal {
            if k % every == 0 {
                put(svg, val(tick), plot_bottom + 13., label, FS, a.w, "middle", "");
            }
        } else {
            put(svg, left - 4., val(tick) + 4., label, FS, left - 6., "end", "");
        }
    }
    if horizontal {
        let fs = (step * 0.8).clamp(FS_MIN, FS);
        let every = (FS_MIN / (step * 0.8)).ceil().max(1.) as usize;
        for i in (0..n).step_by(every) {
            put(svg, left - 5., center(i) + fs * 0.35, &cat_labels[i], fs, left - 13., "end", "");
        }
    } else {
        // Nível mais interno junto ao eixo; os externos abaixo, centrados no trecho do grupo.
        let inner: Vec<String> = data
            .categories
            .iter()
            .map(|p| p.last().map_or_else(|| "Total".to_string(), |k| k.clone().unwrap_or_else(|| no_value().into())))
            .collect();
        let (fs, every, label_w) = category_font(&inner, step, n);
        for i in (0..n).step_by(every) {
            // centrado na categoria, mas sem passar das bordas do eixo
            let half = text_width(&fit(&inner[i], fs, label_w).replace("&amp;", "&"), fs) / 2.;
            let x = center(i).clamp(cat0 + half.min(step * n as f64 / 2.), cat1 - half.min(step * n as f64 / 2.));
            put(svg, x, plot_bottom + 3. + fs, &inner[i], fs, label_w, "middle", "");
        }
        for level in (0..levels.saturating_sub(1)).rev() {
            let row = (levels - 1 - level) as f64;
            let mut i = 0;
            while i < n {
                let mut j = i + 1;
                while j < n && data.categories[j][..=level] == data.categories[i][..=level] {
                    j += 1;
                }
                let name = data.categories[i][level].as_deref().unwrap_or(no_value());
                let x = (center(i) + center(j - 1)) / 2.;
                put(svg, x, plot_bottom + 3. + FS + 15. * row, name, FS, (j - i) as f64 * step * 0.96, "middle", "fill='#475569'");
                if j < n {
                    let xs = cat0 + j as f64 * step;
                    line(svg, (xs, plot_bottom + 2.), (xs, plot_bottom + 15. * (row + 1.)), "#c9d2dc", 1.);
                }
                i = j;
            }
        }
    }

    // Faixa de cada série dentro da categoria (lado a lado).
    let slot = |i: usize, j: usize, shared: bool| {
        if shared {
            return (center(i) - step * 0.4, center(i) + step * 0.4);
        }
        let w = step * 0.8 / s as f64;
        let left = center(i) - step * 0.4 + j as f64 * w;
        (left, left + w)
    };
    let shown_text = |v: f64| if percent { format!("{}{suffix}", num((v * 10.).round() / 10.)) } else { num(v) };
    let mut labels: Vec<Label> = vec![];
    let room = if s == 1 || stacked || percent { step * 0.98 } else { (step * 0.98 / s as f64 * 1.8).min(step) };
    for j in 0..s {
        let color = data.colors[j];
        // Rótulos da série (topo/valor) e, em intervalos, da base; cada lista em ordem de categoria.
        let (mut main, mut base) = (vec![], vec![]);
        if columns {
            for i in 0..n {
                let Some((v0, v1, shown)) = spans[i][j] else { continue };
                let (c0, c1) = slot(i, j, stacked || percent);
                rect(svg, pt(c0, val(v0)), pt(c1, val(v1)), &format!("fill='{color}'"));
                let text = shown_text(shown);
                let mid = (c0 + c1) / 2.;
                if stacked || percent {
                    // Dentro do segmento, em branco, só se couber.
                    let length = (val(v1) - val(v0)).abs();
                    let fits = if horizontal {
                        length >= text_width(&text, FS_LABEL) + 4. && step * 0.8 >= FS_LABEL + 2.
                    } else {
                        length >= FS_LABEL + 2. && (c1 - c0) >= text_width(&text, FS_LABEL)
                    };
                    if fits {
                        let (x, y) = pt(mid, val((v0 + v1) / 2.));
                        labels.push(Label { attrs: "fill='#fff'", ..Label::new(x, y + 3.5, text, None, "middle", a.w) });
                    }
                    continue;
                }
                let (end, start) = (val(v1), val(v0));
                let up = v1 >= v0;
                if horizontal {
                    let y = mid + 3.5;
                    main.push(if up {
                        Label::new(end + 4., y, text, Some(shown), "start", a.w - end - 6.)
                    } else {
                        Label::new(end - 4., y, text, Some(shown), "end", (end - left - 2.).max(1.))
                    });
                    if range {
                        base.push(Label::new(start - 4., y, num(v0), Some(v0), "end", (start - left - 2.).max(1.)));
                    }
                } else {
                    let y = if up { end - 4. } else { end + FS_LABEL + 2. };
                    main.push(Label::new(mid, y, text, Some(shown), "middle", room));
                    if range {
                        base.push(Label::new(mid, start + FS_LABEL + 2., num(v0), Some(v0), "middle", room));
                    }
                }
            }
        } else if glyph {
            for i in 0..n {
                let (c0, c1) = slot(i, j, false);
                let (x, w) = ((c0 + c1) / 2., (c1 - c0) * 0.35);
                let v = |k| data.value(i, j, k);
                let p = |c: f64, value: f64| pt(c, val(value));
                match kind {
                    Stock | Candlestick => {
                        let (Some(open), Some(high), Some(low), Some(close)) = (v(0), v(1), v(2), v(3)) else { continue };
                        line(svg, p(x, high), p(x, low), color, 1.5);
                        if kind == Stock {
                            line(svg, p(x - w, open), p(x, open), color, 2.);
                            line(svg, p(x, close), p(x + w, close), color, 2.);
                        } else {
                            // Corpo cheio quando fecha abaixo da abertura (queda), vazado na alta.
                            let fill = if close < open { color } else { "#fff" };
                            let (b0, b1) = (p(x - w, open), p(x + w, close));
                            let b1 = if (b0.1 - b1.1).abs() < 1. { (b1.0, b0.1 + 1.) } else { b1 };
                            rect(svg, b0, b1, &format!("fill='{fill}' stroke='{color}'"));
                        }
                        let (lx, ly) = p(x, high);
                        main.push(Label::new(lx, ly - 4., num(close), Some(close), "middle", room));
                    }
                    ErrorBar => {
                        let (Some(value), Some(lower), Some(upper)) = (v(0), v(1), v(2)) else { continue };
                        line(svg, p(x, lower), p(x, upper), color, 1.5);
                        line(svg, p(x - w / 2., lower), p(x + w / 2., lower), color, 1.5);
                        line(svg, p(x - w / 2., upper), p(x + w / 2., upper), color, 1.5);
                        let (mx, my) = p(x, value);
                        marker(svg, mx, my, 3.5, color);
                        // Ao lado do marcador, fora da barra vertical.
                        main.push(Label::new(mx + 6., my + 3.5, num(value), Some(value), "start", room * 0.5));
                    }
                    _ => {
                        let (Some(min), Some(q1), Some(median), Some(q3), Some(max), Some(mean)) = (v(0), v(1), v(2), v(3), v(4), v(5)) else { continue };
                        line(svg, p(x, min), p(x, q1), color, 1.);
                        line(svg, p(x, q3), p(x, max), color, 1.);
                        line(svg, p(x - w / 2., min), p(x + w / 2., min), color, 1.);
                        line(svg, p(x - w / 2., max), p(x + w / 2., max), color, 1.);
                        rect(svg, p(x - w, q1), p(x + w, q3), &format!("fill='{color}' fill-opacity='.3' stroke='{color}'"));
                        line(svg, p(x - w, median), p(x + w, median), color, 2.);
                        let (mx, my) = p(x, mean);
                        write!(svg, "<path d='M{:.2} {:.2}l6 6m0 -6l-6 6' stroke='{color}'/>", mx - 3., my - 3.).unwrap();
                        let (lx, ly) = p(x, max);
                        main.push(Label::new(lx, ly - 4., num(median), Some(median), "middle", room));
                    }
                }
            }
        } else {
            let curve = match kind {
                SmoothLine | SmoothArea | SmoothRange => Curve::Smooth,
                SteppedLine => Curve::Stepped,
                _ => Curve::Straight,
            };
            let column: Vec<_> = (0..n).map(|i| spans[i][j]).collect();
            for run in runs(&column) {
                let tops: Vec<_> = run.iter().map(|&(i, (_, b, _))| pt(center(i), val(b))).collect();
                let bases: Vec<_> = run.iter().map(|&(i, (a, _, _))| pt(center(i), val(a))).collect();
                if area || range {
                    let mut back: Vec<_> = bases.clone();
                    back.reverse();
                    let back = path(curve, &back).replacen('M', "L", 1);
                    write!(svg, "<path d='{} {back} Z' fill='{color}' fill-opacity='{}'/>", path(curve, &tops), if range { ".35" } else { ".25" }).unwrap();
                    if range {
                        write!(svg, "<path d='{}' fill='none' stroke='{color}'/>", path(curve, &bases)).unwrap();
                    }
                }
                write!(svg, "<path d='{}' fill='none' stroke='{color}' stroke-width='2'/>", path(curve, &tops)).unwrap();
                let with_marker = kind == LineMarkers || run.len() == 1;
                let radius = if with_marker { 3.5 } else { 1. };
                for (k, (&(_, (v0, v1, shown)), &(x, y))) in run.iter().zip(&tops).enumerate() {
                    if with_marker {
                        marker(svg, x, y, radius, color);
                    }
                    let text = shown_text(shown);
                    if stacked || percent {
                        // Camadas empilhadas: valor no meio da camada, se a espessura comportar.
                        let (y0, y1) = (val(v0), val(v1));
                        if (y0 - y1).abs() >= FS_LABEL + 2. {
                            main.push(Label::new(x, (y0 + y1) / 2. + 3.5, text, Some(shown), "middle", step * 0.98));
                        }
                        continue;
                    }
                    main.push(point_label(&tops, k, x, y, radius, text, shown, step, plot_top, plot_bottom));
                    if range {
                        let (bx, by) = bases[k];
                        base.push(Label::new(bx, (by + radius + 3. + FS_LABEL * 0.8).min(plot_bottom - 2.), num(v0), Some(v0), "middle", step));
                    }
                }
            }
        }
        labels.extend(settle(main, if percent { suffix } else { "" }));
        labels.extend(settle(base, ""));
    }
    if spec.data_labels {
        draw_labels(svg, &labels);
    }
    Ok(())
}

/// Rótulo de valor de linha/área: fica no lado livre do ponto, afastado do marcador pelo raio
/// mais uma folga, para não cobrir o marcador nem os segmentos que saem dele.
#[allow(clippy::too_many_arguments)]
fn point_label(tops: &[(f64, f64)], k: usize, x: f64, y: f64, radius: f64, text: String, value: f64, step: f64, plot_top: f64, plot_bottom: f64) -> Label {
    let gap = radius + 3.;
    // y cresce para baixo: vizinho "acima" tem y menor.
    let rises = |other: Option<&(f64, f64)>| other.is_some_and(|p| p.1 < y - 0.5);
    let left_up = rises(k.checked_sub(1).and_then(|i| tops.get(i)));
    let right_up = rises(tops.get(k + 1));
    let above = (y - gap).max(plot_top - 2.);
    match (left_up, right_up) {
        // vale: os dois segmentos sobem, o espaço livre é abaixo
        (true, true) => Label::new(x, (y + gap + FS_LABEL * 0.8).min(plot_bottom - 2.), text, Some(value), "middle", step),
        // sobe à direita: canto superior esquerdo
        (false, true) => Label::new(x - gap * 0.5, above, text, Some(value), "end", step),
        // sobe à esquerda: canto superior direito
        (true, false) => Label::new(x + gap * 0.5, above, text, Some(value), "start", step),
        // pico ou trecho plano: acima, centrado
        (false, false) => Label::new(x, above, text, Some(value), "middle", step),
    }
}

fn numeric_x(data: &ChartData) -> Result<Vec<Option<f64>>, ChartError> {
    data.categories
        .iter()
        .map(|c| match c.first().cloned().flatten() {
            None => Ok(None),
            Some(k) => k
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Some)
                .ok_or(ChartError::NonNumericCategory { value: k }),
        })
        .collect()
}

fn draw_scatter(svg: &mut String, spec: &ChartSpec, data: &ChartData, a: Bounds) -> Result<(), ChartError> {
    let bubble = spec.chart_type == ChartType::Bubble;
    let xs = numeric_x(data)?;
    let s = data.series.len();
    let points: Vec<(f64, usize, f64, f64)> = xs
        .iter()
        .enumerate()
        .filter_map(|(i, x)| x.map(|x| (i, x)))
        .flat_map(|(i, x)| {
            (0..s).filter_map(move |j| {
                let y = data.value(i, j, 0)?;
                let size = if bubble { data.value(i, j, 1)? } else { 0. };
                Some((x, j, y, size))
            })
        })
        .collect();
    if let Some(p) = points.iter().find(|p| p.3 < 0.) {
        return Err(ChartError::NegativeBubble { value: p.3 });
    }
    if points.is_empty() {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    let mut bottom = series_legend(svg, spec, &data.series, &data.colors, a, a.h - 4.);
    let mut top = a.top;
    if !spec.value_title.trim().is_empty() {
        put(svg, 8., top + 10., &spec.value_title, FS, a.w - 16., "start", "fill='#475569'");
        top += 15.;
    }
    if !spec.category_title.trim().is_empty() {
        bottom -= 15.;
    }
    let max_size = points.iter().map(|p| p.3).fold(0., f64::max);
    let plot_top = top + if spec.data_labels { FS_LABEL + 6. } else { 6. };
    let plot_bottom = bottom - 16.;
    let max_r: f64 = if bubble { ((plot_bottom - plot_top) * 0.12).clamp(6., 22.) } else { 3.5 };
    let fold = |f: fn(&(f64, usize, f64, f64)) -> f64| points.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let ((mut x0, mut x1), (mut y0, mut y1)) = (fold(|p| p.0), fold(|p| p.2));
    // Folga nas bordas para o raio do maior marcador (bolhas não são cortadas pelo eixo).
    let (plot_w, plot_h) = ((a.w - 90.).max(40.), (plot_bottom - plot_top).max(20.));
    let pad = |lo: f64, hi: f64, length: f64| {
        let d = (hi - lo).abs().max(hi.abs().max(1.) * 0.1) * (max_r + 2.) / length;
        (lo - d, hi + d)
    };
    (x0, x1) = pad(x0, x1, plot_w);
    (y0, y1) = pad(y0, y1, plot_h);
    let sy = scale(y0, y1, tick_target(plot_bottom - plot_top))?;
    let y_labels: Vec<String> = sy.ticks.iter().map(|&t| num(t)).collect();
    let left = 8. + widest(&y_labels, FS) + 6.;
    let sx = scale(x0, x1, tick_target(a.w - left - 24.))?;
    let x_labels: Vec<String> = sx.ticks.iter().map(|&t| num(t)).collect();
    let right = a.w - 8. - x_labels.last().map_or(0., |l| text_width(l, FS) / 2.).max(4.);
    if right - left < 20. || plot_bottom - plot_top < 20. {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    if !spec.category_title.trim().is_empty() {
        put(svg, left, bottom + 11., &spec.category_title, FS, a.w - left - 8., "start", "fill='#475569'");
    }
    let px = |x: f64| left + sx.t(x) * (right - left);
    let py = |y: f64| plot_bottom - sy.t(y) * (plot_bottom - plot_top);
    let every = tick_every(&sx, right - left, "");
    for (k, (&t, label)) in sx.ticks.iter().zip(&x_labels).enumerate() {
        line(svg, (px(t), plot_top), (px(t), plot_bottom), "#e3e8ee", 1.);
        if k % every == 0 {
            put(svg, px(t), plot_bottom + 13., label, FS, a.w, "middle", "");
        }
    }
    for (&t, label) in sy.ticks.iter().zip(&y_labels) {
        line(svg, (left, py(t)), (right, py(t)), "#e3e8ee", 1.);
        put(svg, left - 4., py(t) + 4., label, FS, left - 6., "end", "");
    }
    write!(svg, "<path d='M{left:.2} {plot_top:.2}V{plot_bottom:.2}H{right:.2}' fill='none' stroke='#667788'/>").unwrap();
    let radius = |size: f64| if bubble && max_size > 0. { 3. + (max_r - 3.) * (size / max_size).sqrt() } else { 3.5 };
    for &(x, j, y, size) in &points {
        write!(
            svg,
            "<circle cx='{:.2}' cy='{:.2}' r='{:.2}' fill='{}' fill-opacity='{}'/>",
            px(x),
            py(y),
            radius(size),
            data.colors[j],
            if bubble { ".55" } else { "1" }
        )
        .unwrap();
    }
    if spec.data_labels {
        write!(svg, "<g font-size='{FS_LABEL}'>").unwrap();
        for &(x, _, y, size) in &points {
            let label = num(if bubble { size } else { y });
            put(svg, px(x), (py(y) - radius(size) - 3.).max(plot_top - 2.), &label, FS_LABEL, 80., "middle", "");
        }
        svg.push_str("</g>");
    }
    Ok(())
}

/// Área livre para formas e polares, com a legenda abaixo ou à direita (quando sobra largura).
/// Devolve (x0, x1, y0, y1).
fn radial_area(svg: &mut String, spec: &ChartSpec, names: &[String], colors: &[&str], a: Bounds) -> (f64, f64, f64, f64) {
    let (x0, mut x1, y0, mut y1) = (8., a.w - 8., a.top + 4., a.h - 6.);
    if spec.legend && !names.is_empty() {
        if x1 - x0 > (y1 - y0) * 1.25 {
            let lg = legend_side(names, x1, y0, y1, (a.w * 0.4).max(60.));
            draw_legend(svg, names, colors, &lg);
            x1 -= lg.used;
        } else {
            let lg = legend_below(names, x0, x1, y1, (y1 - y0) * 0.4);
            draw_legend(svg, names, colors, &lg);
            y1 -= lg.used;
        }
    }
    (x0, x1, y0, y1)
}

fn draw_polar(svg: &mut String, spec: &ChartSpec, data: &ChartData, a: Bounds) -> Result<(), ChartError> {
    let radar = spec.chart_type == ChartType::Radar;
    let n = data.categories.len();
    let angles: Vec<Option<f64>> = if radar {
        (0..n).map(|i| Some(TAU * i as f64 / n as f64)).collect()
    } else {
        numeric_x(data)?.into_iter().map(|x| x.map(|d| d.rem_euclid(360.).to_radians())).collect()
    };
    let (x0, x1, y0, y1) = radial_area(svg, spec, &data.series, &data.colors, a);
    let spokes: Vec<(f64, String)> = if radar {
        (0..n).map(|i| (TAU * i as f64 / n as f64, data.category_label(i))).collect()
    } else {
        (0..12).map(|k| ((k as f64 * 30.).to_radians(), format!("{}°", k * 30))).collect()
    };
    let names: Vec<String> = spokes.iter().map(|s| s.1.clone()).collect();
    let label_w = widest(&names, FS_LABEL).min((x1 - x0) * 0.22) + 4.;
    let radius = ((x1 - x0) / 2. - label_w - 6.).min((y1 - y0) / 2. - FS - 4.);
    if radius < 15. {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    let (cx, cy) = ((x0 + x1) / 2., (y0 + y1) / 2.);
    let values: Vec<f64> = data.points.iter().flatten().flatten().copied().collect();
    let sc = scale(
        values.iter().copied().fold(0., f64::min),
        values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        (radius / 25.).clamp(2., 5.),
    )?;
    let at = |a: f64, v: f64| {
        let r = sc.t(v) * radius;
        (cx + r * a.sin(), cy - r * a.cos())
    };
    // Grade: polígonos no radar, círculos e raios de 30° no polar.
    for &tick in &sc.ticks[1..] {
        if radar {
            let ring: Vec<_> = (0..n).map(|i| at(TAU * i as f64 / n as f64, tick)).collect();
            write!(svg, "<path d='{} Z' fill='none' stroke='#e3e8ee'/>", path(Curve::Straight, &ring)).unwrap();
        } else {
            write!(svg, "<circle cx='{cx:.2}' cy='{cy:.2}' r='{:.2}' fill='none' stroke='#e3e8ee'/>", sc.t(tick) * radius).unwrap();
        }
    }
    let every = if !radar && radius < 60. { 3 } else { 1 };
    for (k, (angle, label)) in spokes.iter().enumerate() {
        line(svg, (cx, cy), at(*angle, sc.hi), "#c9d2dc", 1.);
        if k % every != 0 {
            continue;
        }
        let anchor = if angle.sin() > 0.1 { "start" } else if angle.sin() < -0.1 { "end" } else { "middle" };
        let r = radius + 6.;
        put(svg, cx + r * angle.sin(), cy - r * angle.cos() + 4., label, FS_LABEL, label_w, anchor, "");
    }
    for &tick in &sc.ticks[1..] {
        let (x, y) = at(0., tick);
        put(svg, x + 3., y + 10., &num(tick), FS_LABEL - 1., 60., "start", "fill='#64748B'");
    }
    let mut labels = vec![];
    for j in 0..data.series.len() {
        let color = data.colors[j];
        let mut pts: Vec<(f64, f64)> = (0..n).filter_map(|i| Some((angles[i]?, data.value(i, j, 0)?))).collect();
        if !radar {
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let xy: Vec<_> = pts.iter().map(|&(a, v)| at(a, v)).collect();
        if xy.is_empty() {
            continue;
        }
        if radar && pts.len() == n {
            write!(svg, "<path d='{} Z' fill='{color}' fill-opacity='.15' stroke='{color}' stroke-width='2'/>", path(Curve::Straight, &xy)).unwrap();
        } else {
            write!(svg, "<path d='{}' fill='none' stroke='{color}' stroke-width='2'/>", path(Curve::Straight, &xy)).unwrap();
        }
        for (&(x, y), &(angle, v)) in xy.iter().zip(&pts) {
            marker(svg, x, y, 3., color);
            // Para fora do centro, além do marcador.
            // perto da borda o rótulo vai para dentro, para não cobrir o nome da categoria
            let out = if sc.t(v) > 0.75 { -10. } else { 9. };
            let (dx, dy) = (angle.sin() * out, -angle.cos() * out);
            labels.push((x + dx, y + dy + 3.5, num(v)));
        }
    }
    if spec.data_labels {
        write!(svg, "<g font-size='{FS_LABEL}'>").unwrap();
        for (x, y, l) in labels {
            put(svg, x, y, &l, FS_LABEL, 70., "middle", "");
        }
        svg.push_str("</g>");
    }
    Ok(())
}

/// Fatias de formas: negativos não têm representação; mais de 12 categorias mantêm as 11 maiores
/// (na ordem original) e somam as demais em "Outros", para que nenhuma cor se repita.
/// Cada fatia leva a cor da posição global da categoria (paleta estável) ou da própria posição.
type Slices = (Vec<(String, Option<f64>)>, Vec<&'static str>);

fn slices(spec: &ChartSpec, data: &ChartData) -> Result<Slices, ChartError> {
    let (values, ranks) = merged_slices(spec, data)?;
    let preferred: Vec<usize> = ranks.iter().enumerate().map(|(k, r)| r.unwrap_or(k)).collect();
    Ok((values, resolve_colors(&preferred)))
}

#[allow(clippy::type_complexity)]
fn merged_slices(spec: &ChartSpec, data: &ChartData) -> Result<(Vec<(String, Option<f64>)>, Vec<Option<usize>>), ChartError> {
    let mut out = Vec::with_capacity(data.categories.len());
    for i in 0..data.categories.len() {
        match data.value(i, 0, 0) {
            Some(v) if v < 0. => {
                return Err(ChartError::NegativeSlice { kind: spec.chart_type, category: data.category_label(i), value: v });
            }
            v => out.push((data.category_label(i), v.filter(|&v| v > 0.))),
        }
    }
    let rank = |i: usize| data.category_rank.get(i).copied().flatten();
    if out.len() <= COLORS.len() {
        let ranks = (0..out.len()).map(rank).collect();
        return Ok((out, ranks));
    }
    let mut ranked: Vec<usize> = (0..out.len()).collect();
    ranked.sort_by(|&x, &y| out[y].1.unwrap_or(0.).total_cmp(&out[x].1.unwrap_or(0.)).then(x.cmp(&y)));
    let keep: BTreeSet<usize> = ranked.into_iter().take(COLORS.len() - 1).collect();
    let rest: f64 = out.iter().enumerate().filter(|(i, _)| !keep.contains(i)).filter_map(|(_, s)| s.1).sum();
    let mut ranks: Vec<Option<usize>> = keep.iter().map(|&i| rank(i)).collect();
    let mut kept: Vec<_> = out.into_iter().enumerate().filter(|(i, _)| keep.contains(i)).map(|(_, s)| s).collect();
    // "Outros (N)" com a quantidade agrupada: não se confunde com uma categoria real "Outros".
    let count = data.categories.len() - (COLORS.len() - 1);
    kept.push((format!("{} ({count})", l10n("Outros", "Others", "Otros")), (rest > 0.).then_some(rest)));
    ranks.push(Some(COLORS.len() - 1)); // cinza
    Ok((kept, ranks))
}

fn slice_path(cx: f64, cy: f64, r0: f64, r1: f64, a0: f64, a1: f64) -> String {
    if a1 - a0 >= TAU - 1e-9 {
        return format!("{} {}", slice_path(cx, cy, r0, r1, a0, a0 + PI), slice_path(cx, cy, r0, r1, a0 + PI, a1));
    }
    let p = |r: f64, a: f64| (cx + r * a.sin(), cy - r * a.cos());
    let large = u8::from(a1 - a0 > PI);
    let ((x0, y0), (x1, y1)) = (p(r1, a0), p(r1, a1));
    if r0 == 0. {
        format!("M{cx:.2} {cy:.2} L{x0:.2} {y0:.2} A{r1:.2} {r1:.2} 0 {large} 1 {x1:.2} {y1:.2} Z")
    } else {
        let ((x2, y2), (x3, y3)) = (p(r0, a1), p(r0, a0));
        format!("M{x0:.2} {y0:.2} A{r1:.2} {r1:.2} 0 {large} 1 {x1:.2} {y1:.2} L{x2:.2} {y2:.2} A{r0:.2} {r0:.2} 0 {large} 0 {x3:.2} {y3:.2} Z")
    }
}

fn draw_pie(svg: &mut String, spec: &ChartSpec, data: &ChartData, a: Bounds) -> Result<(), ChartError> {
    use ChartType::*;
    let (values, colors) = slices(spec, data)?;
    let total: f64 = values.iter().filter_map(|s| s.1).sum();
    if total <= 0. {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    let names: Vec<String> = values.iter().map(|s| s.0.clone()).collect();
    let (x0, x1, y0, y1) = radial_area(svg, spec, &names, &colors, a);
    let exploded = matches!(spec.chart_type, ExplodedPie | ExplodedDoughnut) && values.iter().filter(|s| s.1.is_some()).count() > 1;
    let fit_r = ((x1 - x0).min(y1 - y0) / 2. - 2.).max(8.);
    let explode = if exploded { (fit_r * 0.07).max(3.) } else { 0. };
    let r = fit_r - explode;
    let (cx, cy) = ((x0 + x1) / 2., (y0 + y1) / 2.);
    let r0 = if matches!(spec.chart_type, Doughnut | ExplodedDoughnut) { r * 0.55 } else { 0. };
    let fs = (r * 0.15).clamp(FS_MIN, FS);
    let mut angle = 0.;
    let mut labels = vec![];
    for (i, (_, v)) in values.iter().enumerate() {
        let Some(v) = *v else { continue };
        let sweep = v / total * TAU;
        let mid = angle + sweep / 2.;
        let (dx, dy) = (explode * mid.sin(), -explode * mid.cos());
        let color = colors[i];
        if sweep >= TAU - 1e-9 {
            // Uma única fatia: círculo (ou anel) inteiro, sem a costura de dois semicírculos.
            let ring = |r: f64| format!("M{:.2} {cy:.2} a{r:.2} {r:.2} 0 1 0 {:.2} 0 a{r:.2} {r:.2} 0 1 0 {:.2} 0 Z", cx - r, 2. * r, -2. * r);
            let hole = if r0 > 0. { format!(" {}", ring(r0)) } else { String::new() };
            write!(svg, "<path d='{}{hole}' fill='{color}' fill-rule='evenodd'/>", ring(r)).unwrap();
        } else {
            write!(svg, "<path d='{}' fill='{color}' stroke='#fff'/>", slice_path(cx + dx, cy + dy, r0, r, angle, angle + sweep)).unwrap();
        }
        let lr = if r0 > 0. { (r0 + r) / 2. } else { r * 0.62 };
        let text = pct(v / total * 100.);
        // Só dentro da fatia: arco no raio do rótulo e espessura do anel precisam comportar o texto.
        let room = if sweep >= PI { f64::INFINITY } else { 2. * lr * (sweep / 2.).sin() };
        if room >= text_width(&text, fs) * 0.9 && (r0 == 0. || r - r0 >= fs + 2.) {
            labels.push((cx + dx + lr * mid.sin(), cy + dy - lr * mid.cos() + fs * 0.35, text));
        }
        angle += sweep;
    }
    if spec.data_labels {
        write!(svg, "<g font-size='{}' fill='#fff' font-weight='bold'>", trim(fs)).unwrap();
        for (x, y, l) in labels {
            put(svg, x, y, &l, fs, r, "middle", "");
        }
        svg.push_str("</g>");
    }
    Ok(())
}

fn draw_funnel(svg: &mut String, spec: &ChartSpec, data: &ChartData, a: Bounds) -> Result<(), ChartError> {
    let (values, colors) = slices(spec, data)?;
    let total: f64 = values.iter().filter_map(|s| s.1).sum();
    let max = values.iter().filter_map(|s| s.1).fold(0., f64::max);
    if total <= 0. {
        no_data(svg, a.w, a.top, a.h);
        return Ok(());
    }
    let names: Vec<String> = values.iter().map(|s| s.0.clone()).collect();
    let (x0, x1, top, bottom) = radial_area(svg, spec, &names, &colors, a);
    // Rótulos à direita da forma: valor, ou "categoria: valor" quando não há legenda.
    let texts: Vec<String> = values
        .iter()
        .map(|(name, v)| v.map_or_else(String::new, |v| if spec.legend { num(v) } else { format!("{name}: {}", num(v)) }))
        .collect();
    let label_w = if spec.data_labels { (widest(&texts, FS_LABEL) + 8.).min((x1 - x0) * 0.45) } else { 0. };
    let width = (x1 - x0 - label_w).max(20.);
    let cx = x0 + width / 2.;
    let h = bottom - top;
    let n = values.len();
    let mut labels = vec![];
    if spec.chart_type == ChartType::Funnel {
        // Funil: largura proporcional ao valor, segmentos de mesma altura.
        let seg = h / n as f64;
        let w = |i: usize| values.get(i).and_then(|s| s.1).unwrap_or(0.) / max * width;
        for i in 0..n {
            if values[i].1.is_none() {
                continue;
            }
            let (y0, y1) = (top + i as f64 * seg, top + (i + 1) as f64 * seg - 2f64.min(seg * 0.2));
            let (w0, w1) = (w(i), if i + 1 < n { w(i + 1) } else { w(i) * 0.6 });
            write!(
                svg,
                "<path d='M{:.2} {y0:.2}H{:.2}L{:.2} {y1:.2}H{:.2}Z' fill='{}'/>",
                cx - w0 / 2.,
                cx + w0 / 2.,
                cx + w1 / 2.,
                cx - w1 / 2.,
                colors[i]
            )
            .unwrap();
            labels.push((cx + (w0 + w1) / 4. + 6., (y0 + y1) / 2. + 3.5, i));
        }
    } else {
        // Pirâmide: altura proporcional ao valor; a primeira categoria fica na base.
        let half = |y: f64| (y - top) / h * width / 2.;
        let mut acc = 0.;
        for i in 0..n {
            let Some(v) = values[i].1 else { continue };
            let ya = top + h - acc / total * h;
            acc += v;
            let yb = top + h - acc / total * h;
            let (ybase, ytop) = (ya - 0.5, (yb + 0.5).min(ya - 0.5));
            write!(
                svg,
                "<path d='M{:.2} {ytop:.2}H{:.2}L{:.2} {ybase:.2}H{:.2}Z' fill='{}'/>",
                cx - half(ytop),
                cx + half(ytop),
                cx + half(ybase),
                cx - half(ybase),
                colors[i]
            )
            .unwrap();
            if ya - yb >= FS_LABEL * 0.8 {
                labels.push((cx + half((ya + yb) / 2.) + 6., (ya + yb) / 2. + 3.5, i));
            }
        }
    }
    if spec.data_labels {
        write!(svg, "<g font-size='{FS_LABEL}'>").unwrap();
        for (x, y, i) in labels {
            put(svg, x, y, &texts[i], FS_LABEL, x1 - x, "start", "");
        }
        svg.push_str("</g>");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use polars::df;

    fn spec() -> ChartSpec {
        serde_json::from_str(r#"{"chartType":"line","categoryField":"x","valueField":"y","dataSource":"ds","aggregate":"sum","seriesField":"s"}"#).unwrap()
    }

    #[test]
    fn repeated_categories_sparse_series_and_nulls() {
        let df = df!("x" => [Some("B"),Some("B"),None,Some("A")],
                     "s" => ["first","first","second","second"],
                     "y" => [Some(4),Some(-6),Some(3),None])
        .unwrap();
        let mut spec = spec();
        for (agg, answer) in [
            (MatrixAggregate::Sum, -2.),
            (MatrixAggregate::Avg, -1.),
            (MatrixAggregate::Min, -6.),
            (MatrixAggregate::Max, 4.),
            (MatrixAggregate::Count, 2.),
            (MatrixAggregate::DistinctCount, 2.),
        ] {
            spec.aggregate = agg;
            let data = aggregate(&spec, &df).unwrap();
            assert_eq!(
                data.categories,
                [vec![Some("B".into())], vec![None], vec![Some("A".into())]]
            );
            let second = if matches!(agg, MatrixAggregate::Count | MatrixAggregate::DistinctCount) {
                1.
            } else {
                3.
            };
            assert_eq!(
                data.points,
                [
                    vec![Some(answer), None],
                    vec![None, Some(second)],
                    vec![None, None]
                ]
            );
        }
    }

    #[test]
    fn nested_groups_cross_each_value_without_merging_equal_child_names() {
        let df = df!("x" => ["A","B","A","A"], "period" => ["Jan","Jan","Feb","Jan"],
                     "s" => ["North","South","North","North"], "channel" => ["Web"; 4],
                     "y" => [8,2,3,4])
        .unwrap();
        let mut spec = spec();
        spec.category_levels.push("period".into());
        spec.series_levels.push("channel".into());
        spec.value_caption = "Total".into();
        spec.additional_values =
            serde_json::from_str(r#"[{"field":"y","aggregate":"avg","caption":"Mean"}]"#).unwrap();
        let data = aggregate(&spec, &df).unwrap();
        assert_eq!(
            data.series,
            [
                "North / Web / Total",
                "North / Web / Mean",
                "South / Web / Total",
                "South / Web / Mean"
            ]
        );
        assert_eq!(
            data.points,
            [
                vec![Some(12.), Some(6.), None, None],
                vec![Some(3.), Some(3.), None, None],
                vec![None, None, Some(2.), Some(2.)]
            ]
        );
        spec.category_field.clear();
        spec.category_levels.clear();
        spec.series_field.clear();
        spec.series_levels.clear();
        let totals = aggregate(&spec, &df).unwrap();
        assert_eq!(totals.series, ["Total", "Mean"]);
        assert_eq!(totals.points, [vec![Some(17.), Some(4.25)]]);
    }

    #[test]
    fn rejects_text_as_number_and_excess_members() {
        let df = df!("x" => ["a"], "y" => ["12"], "s" => ["only"]).unwrap();
        assert!(draw(&spec(), &df, 0., 0.).unwrap_err().to_string().contains("'y'"));
        let indexes: Vec<_> = (0..33).collect();
        let df = df!("x" => &indexes, "y" => &indexes, "s" => &indexes).unwrap();
        assert!(
            draw(&spec(), &df, 0., 0.)
                .unwrap_err()
                .to_string()
                .contains("6 grupos de série")
        );
        let mut single = spec();
        single.series_field.clear();
        assert!(draw(&single, &df, 0., 0.).unwrap_err().to_string().contains("32 categorias"));
        assert!(
            draw(&single, &df.slice(0, 0), 0., 0.)
                .unwrap()
                .contains("Sem dados")
        );
    }

    #[test]
    fn drawing_is_stable_and_escapes_labels_in_all_modes() {
        let df = df!("x" => ["<", "&"], "y" => [-1, 4], "s" => ["a","a"]).unwrap();
        let mut spec = spec();
        for kind in [ChartType::Column, ChartType::Area, ChartType::Line] {
            spec.chart_type = kind;
            let svg = draw(&spec, &df, 0., 0.).unwrap();
            assert!(svg.contains("&lt;") && svg.contains("&amp;"));
            assert_eq!(svg, draw(&spec, &df, 0., 0.).unwrap());
            if kind == ChartType::Area {
                assert!(svg.contains("fill-opacity"));
            }
        }
    }

    fn sample(kind: ChartType, values: &[&str]) -> ChartSpec {
        let mut spec = spec();
        spec.chart_type = kind;
        spec.value_field = values[0].into();
        spec.additional_values = values[1..].iter()
            .map(|f| serde_json::from_value(serde_json::json!({"field": f, "aggregate": "max"})).unwrap())
            .collect();
        if kind.single_series() { spec.series_field.clear(); }
        spec
    }

    #[test]
    fn every_ssrs_type_renders_deterministically() {
        let df = df!("x" => [10, 20, 30, 10, 20, 30], "s" => ["a","a","a","b","b","b"],
                     "y" => [3., 5., 4., 2., 6., 1.], "lo" => [1., 2., 2., 1., 3., 0.],
                     "hi" => [6., 8., 7., 4., 9., 3.], "op" => [2., 4., 5., 3., 5., 2.]).unwrap();
        for kind in ChartType::ALL {
            let fields: &[&str] = match kind.value_roles().map(<[_]>::len) {
                Some(2) => &["lo", "hi"], Some(3) => &["y", "lo", "hi"],
                Some(4) => &["op", "hi", "lo", "y"], _ => &["y"],
            };
            let spec = sample(kind, fields);
            let svg = draw(&spec, &df, 0., 0.).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(!svg.contains("NaN") && !svg.contains("inf"), "{kind:?}");
            assert!(svg.contains("<path") || svg.contains("<rect") || svg.contains("<circle"), "{kind:?}");
            assert_eq!(svg, draw(&spec, &df, 0., 0.).unwrap(), "{kind:?}");
            if let Ok(dir) = std::env::var("NOVA_CHART_DUMP") {
                std::fs::write(format!("{dir}/{kind:?}.svg"), &svg).unwrap();
            }
        }
    }

    #[test]
    fn stacked_and_percent_accumulate_per_category() {
        let df = df!("x" => ["A","A"], "s" => ["p","q"], "y" => [1., 3.]).unwrap();
        assert!(draw(&sample(ChartType::PercentColumn, &["y"]), &df, 0., 0.).unwrap().contains(">100%<"));
        let mut spec = sample(ChartType::PercentColumn, &["y"]);
        spec.data_labels = true;
        let svg = draw(&spec, &df, 0., 0.).unwrap();
        assert!(svg.contains(">25%<") && svg.contains(">75%<"));
        spec.chart_type = ChartType::StackedBar;
        let svg = draw(&spec, &df, 0., 0.).unwrap();
        assert!(svg.contains(">1<") && svg.contains(">3<"));
    }

    #[test]
    fn box_plot_uses_inclusive_quartiles() {
        assert_eq!(box_stats(&[4., 1., 3., 2.]),
            [Some(1.), Some(1.75), Some(2.5), Some(3.25), Some(4.), Some(2.5)]);
        assert_eq!(box_stats(&[]), vec![None; 6]);
    }

    #[test]
    fn shapes_and_coordinates_reject_invalid_data() {
        let df = df!("x" => ["A","B"], "y" => [3., -1.], "s" => ["a","a"]).unwrap();
        assert!(draw(&sample(ChartType::Pie, &["y"]), &df, 0., 0.).unwrap_err().to_string().contains("negativo"));
        assert!(draw(&sample(ChartType::Scatter, &["y"]), &df, 0., 0.).unwrap_err().to_string().contains("não é numérica"));
        let mut multi = sample(ChartType::Doughnut, &["y"]);
        multi.series_field = "s".into();
        assert!(draw(&multi, &df, 0., 0.).is_err());
        assert!(draw(&sample(ChartType::Stock, &["y"]), &df, 0., 0.).unwrap_err().to_string().contains("4 valor"));
        let full = df!("x" => ["A"], "y" => [5.], "s" => ["a"]).unwrap();
        // Uma única fatia: círculo inteiro (dois semicírculos), sem deslocamento de destaque.
        let svg = draw(&sample(ChartType::ExplodedPie, &["y"]), &full, 0., 0.).unwrap();
        assert!(svg.contains("fill-rule='evenodd'") && !svg.contains(" A"), "{svg}");
    }

    fn texts(svg: &str) -> Vec<(f64, f64, f64, String)> {
        // (x, y, font-size, conteúdo) de cada <text>
        svg.split("<text ").skip(1).map(|t| {
            let attr = |name: &str| t.split(&format!("{name}='")).nth(1).and_then(|v| v.split('\'').next()).and_then(|v| v.parse().ok());
            let body = t.split('>').nth(1).unwrap_or("").split('<').next().unwrap_or("").to_string();
            (attr("x").unwrap_or(0.), attr("y").unwrap_or(0.), attr("font-size").unwrap_or(FS), body)
        }).collect()
    }

    fn regions() -> DataFrame {
        df!("x" => ["Sudeste", "Nordeste", "Sul", "Centro-Oeste"], "y" => [1208.5, 1184.2, 965.8, 240.1],
            "s" => ["a"; 4]).unwrap()
    }

    #[test]
    fn compact_cartesian_category_labels_fit_in_one_line() {
        // 82 mm de largura: "Centro-Oeste" inteiro, numa linha, dentro do passo da categoria.
        let mut spec = sample(ChartType::Column, &["y"]);
        spec.series_field.clear();
        for width in [82., 70.] {
            let svg = draw(&spec, &regions(), width, 60.).unwrap();
            let label = texts(&svg).into_iter().find(|t| t.3 == "Centro-Oeste").unwrap_or_else(|| panic!("{svg}"));
            let (w, _) = canvas(width, 60.);
            let step = (w - 12. - 30.) / 4.;
            assert!(text_width(&label.3, label.2) <= step, "{width} mm: fonte {} não cabe em {step}", label.2);
            assert!(!svg.contains('…'), "{svg}");
        }
        // Horizontal: o rótulo longo também fica inteiro quando há espaço à esquerda.
        spec.chart_type = ChartType::Bar;
        let svg = draw(&spec, &regions(), 82., 60.).unwrap();
        assert!(texts(&svg).iter().any(|t| t.3 == "Centro-Oeste"), "{svg}");
    }

    #[test]
    fn pie_and_doughnut_identify_every_category_in_wide_square_and_narrow_elements() {
        for kind in [ChartType::Pie, ChartType::Doughnut, ChartType::ExplodedPie, ChartType::Funnel] {
            let spec = sample(kind, &["y"]);
            for (w, h) in [(150., 62.), (62., 62.), (40., 62.), (93., 30.)] {
                let svg = draw(&spec, &regions(), w, h).unwrap();
                let shown: Vec<_> = texts(&svg).into_iter().map(|t| t.3).collect();
                let named = ["Sudeste", "Nordeste", "Sul", "Centro-Oeste"].iter().filter(|n| shown.iter().any(|s| s == *n)).count();
                let hidden: usize = shown.iter().filter_map(|s| s.strip_prefix('+')).filter_map(|n| n.parse::<usize>().ok()).sum();
                assert_eq!(named + hidden, 4, "{kind:?} {w}×{h}: {shown:?}");
                assert!(svg.contains(&format!("viewBox='0 0 {:.2} {:.2}'", canvas(w, h).0, canvas(w, h).1)));
            }
        }
    }

    #[test]
    fn radial_legend_summarizes_hidden_categories_as_plus_n() {
        let names: Vec<String> = (1..=10).map(|i| format!("Categoria {i}")).collect();
        let df = df!("x" => &names, "y" => (1..=10).map(f64::from).collect::<Vec<_>>(), "s" => vec!["a"; 10]).unwrap();
        let svg = draw(&sample(ChartType::Doughnut, &["y"]), &df, 40., 50.).unwrap();
        let shown: Vec<_> = texts(&svg).into_iter().map(|t| t.3).collect();
        let plus = shown.iter().find_map(|s| s.strip_prefix('+')).and_then(|n| n.parse::<usize>().ok()).expect("+N");
        let named = names.iter().filter(|n| shown.iter().any(|s| s == *n)).count();
        assert_eq!(named + plus, 10, "{shown:?}");
    }

    #[test]
    fn more_than_twelve_slices_group_the_smallest_into_others_without_repeating_colors() {
        let names: Vec<String> = (1..=14).map(|i| format!("S{i:02}")).collect();
        let values: Vec<f64> = (1..=14).map(f64::from).collect();
        let df = df!("x" => &names, "y" => &values, "s" => vec!["a"; 14]).unwrap();
        let mut spec = sample(ChartType::Pie, &["y"]);
        spec.data_labels = true;
        let svg = draw(&spec, &df, 120., 80.).unwrap();
        let fills: Vec<&str> = svg.split("<path d='").skip(1).filter_map(|p| p.split("fill='").nth(1)?.split('\'').next()).collect();
        assert_eq!(fills.len(), 12);
        assert_eq!(fills.iter().collect::<BTreeSet<_>>().len(), 12, "{fills:?}");
        let shown: Vec<_> = texts(&svg).into_iter().map(|t| t.3).collect();
        assert!(shown.contains(&"Outros (3)".to_string()) && !shown.contains(&"S01".to_string()) && shown.contains(&"S14".to_string()), "{shown:?}");
        // Outros = 1 + 2 + 3 = 6 de 105
        assert!(shown.contains(&"5,7%".to_string()), "{shown:?}");
    }

    #[test]
    fn line_and_area_value_label_clears_marker_and_segment() {
        // Pico: acima; vale: abaixo; subida à direita/esquerda: canto livre.
        let peak = point_label(&[(0., 50.), (10., 10.), (20., 50.)], 1, 10., 10., 3.5, "p".into(), 1., 30., 0., 100.);
        assert!(peak.y <= 10. - 6.5 && peak.anchor == "middle");
        let valley = point_label(&[(0., 10.), (10., 50.), (20., 10.)], 1, 10., 50., 3.5, "v".into(), 1., 30., 0., 100.);
        assert!(valley.y - FS_LABEL * 0.8 >= 50. + 6.5 - 0.01, "{}", valley.y);
        let rising = point_label(&[(0., 50.), (10., 40.), (20., 10.)], 1, 10., 40., 3.5, "r".into(), 1., 30., 0., 100.);
        assert!(rising.anchor == "end" && rising.x < 10. && rising.y <= 40. - 6.5);
        // No SVG: nenhum rótulo invade o marcador (raio 3,5 + folga) em linha com marcadores e área.
        let df = df!("x" => ["A", "B", "C", "D", "E"], "y" => [72., 30., 72., 90., 10.], "s" => ["a"; 5]).unwrap();
        for kind in [ChartType::LineMarkers, ChartType::Line, ChartType::SmoothLine, ChartType::SteppedLine, ChartType::Area, ChartType::SmoothArea] {
            let mut spec = sample(kind, &["y"]);
            spec.series_field.clear();
            spec.data_labels = true;
            let svg = draw(&spec, &df, 93., 62.).unwrap();
            let circles: Vec<(f64, f64)> = svg.split("<circle ").skip(1).map(|c| {
                let a = |n: &str| c.split(&format!("{n}='")).nth(1).unwrap().split('\'').next().unwrap().parse::<f64>().unwrap();
                (a("cx"), a("cy"))
            }).collect();
            let labels: Vec<_> = texts(&svg).into_iter().filter(|t| t.3 == "72" || t.3 == "90" || t.3 == "10" || t.3 == "30").collect();
            assert_eq!(labels.len(), 5, "{kind:?}: {svg}");
            for (cx, cy) in circles {
                for l in &labels {
                    // caixa do texto: [y - 0,8·fs, y + 0,2·fs]
                    let (top, bottom) = (l.1 - FS_LABEL * 0.8, l.1 + FS_LABEL * 0.2);
                    let near_x = (l.0 - cx).abs() < text_width(&l.3, FS_LABEL);
                    assert!(!(near_x && top < cy + 3.5 && bottom > cy - 3.5), "{kind:?}: '{}' sobre o marcador ({cx},{cy})", l.3);
                }
            }
        }
    }

    #[test]
    fn radial_messages_and_percentages_follow_the_report_locale() {
        use crate::expression::format::set_locale;
        let df = df!("x" => ["A", "B", "C"], "y" => [1., 1., 1.], "s" => ["a"; 3]).unwrap();
        let negative = df!("x" => ["A", "B"], "y" => [3., -1.5], "s" => ["a"; 2]).unwrap();
        let mut spec = sample(ChartType::Pie, &["y"]);
        spec.data_labels = true;
        for (locale, share, message, empty) in [
            (Locale::PtBr, "33,3%", "O gráfico de pizza não aceita valores negativos ('B': -1,5)", "Sem dados"),
            (Locale::EnUs, "33.3%", "The pie chart does not accept negative values ('B': -1.5)", "No data"),
            (Locale::EsEs, "33,3 %", "El gráfico circular no acepta valores negativos ('B': -1,5)", "Sin datos"),
        ] {
            set_locale(locale);
            assert!(draw(&spec, &df, 0., 0.).unwrap().contains(&format!(">{share}<")), "{locale:?}");
            let err = draw(&spec, &negative, 0., 0.).unwrap_err();
            assert_eq!(err.code(), "chartNegativeSlice");
            assert!(err.to_string().starts_with(message), "{locale:?}: {err}");
            assert!(draw(&spec, &df.slice(0, 0), 0., 0.).unwrap().contains(empty));
            let line = draw(&sample(ChartType::Line, &["y"]), &df!("x" => ["A"], "y" => [2.5], "s" => ["a"]).unwrap(), 0., 0.).unwrap();
            let decimal = if locale == Locale::EnUs { "2.5" } else { "2,5" };
            assert!(texts(&line).iter().any(|t| t.3.starts_with(&decimal[..2]) && t.3.contains(&decimal[1..2])), "{locale:?}: {line}");
            assert!(error_box(&spec, 93., 62., &err.to_string()).contains(&message[..12]));
        }
        set_locale(Locale::PtBr);
    }

    #[test]
    fn numbers_are_localized_compact_and_free_of_float_noise() {
        use crate::expression::format::set_locale;
        set_locale(Locale::PtBr);
        assert_eq!(num(0.1 + 0.2), "0,3");
        assert_eq!(num(1948800.), "1.948.800");
        assert_eq!(num(-36032.83), "-36.033");
        assert_eq!(num(2.5), "2,5");
        assert_eq!(compact(316479.13), "316 mil");
        assert_eq!(compact(1948800.), "1,9 mi");
        set_locale(Locale::EnUs);
        assert_eq!(num(1948800.), "1,948,800");
        assert_eq!(compact(316479.13), "316K");
        set_locale(Locale::PtBr);
        // 100% empilhado não cria marca de 125% por ruído de soma.
        assert_eq!(scale(0., 100.00000000001, 4.).unwrap().hi, 100.);
    }

    #[test]
    fn parent_fields_are_extracted_from_the_row_filter() {
        assert_eq!(parent_fields("Fields.valor > 0"), None);
        assert_eq!(parent_fields("Fields.regiao == Parent.regiao && Parent.ano == Fields.ano"), Some(vec!["ano".into(), "regiao".into()]));
        assert_eq!(parent_fields("Fields.x == Parent[\"a b\"]"), Some(vec![]));
        assert_eq!(parent_fields("Fields.MyParent == 1"), None);
    }

    #[test]
    fn parent_inside_literals_and_with_spaces() {
        assert_eq!(parent_fields(r#"Fields.nome == "Parent.x""#), None);
        assert_eq!(parent_fields("Fields.nome == 'Parent' // Parent.y"), None);
        assert_eq!(parent_fields("Fields.regiao == Parent . regiao"), Some(vec!["regiao".into()]));
        assert_eq!(parent_fields("Fields.a == Parent?.b && \"Parent.c\" != Fields.d"), Some(vec!["b".into()]));
    }

    #[test]
    fn filter_plan_takes_only_safe_conjunctions() {
        let plan = plan_filter("Fields.regiao == Parent.regiao && Fields.valor > Group.Sum_valor / 10").unwrap();
        assert_eq!(plan.keys, [("regiao".to_string(), "regiao".to_string())]);
        assert_eq!(plan.rest, "(Fields.valor > Group.Sum_valor / 10)");
        let plan = plan_filter("(Parent . ano == Fields.ano) && Fields.regiao == Parent.regiao").unwrap();
        assert_eq!(plan.keys.len(), 2);
        assert!(plan.rest.is_empty());
        // "||" no texto não impede; "||" fora do texto impede (precedência mudaria o sentido).
        assert!(plan_filter(r#"Fields.r == Parent.r && Fields.s != "a || b""#).is_some());
        for unsafe_filter in ["Fields.r == Parent.r || Fields.x", "Fields.r == Parent.r & true", "Fields.r != Parent.r",
                              "Fields.r == Parent.r + 1", "Fields.valor > 0", "(Fields.r == Parent.r", "Fields.r == Parent.r; true"] {
            assert!(plan_filter(unsafe_filter).is_none() || plan_filter(unsafe_filter).unwrap().keys.is_empty(), "{unsafe_filter}");
        }
        assert_eq!(plan_filter("Fields.r == Parent.r + 1"), None);
    }

    #[test]
    fn real_category_named_others_and_more_than_32_slices() {
        // Categoria real "Outros" convive com o agrupamento "Outros (N)".
        let mut names: Vec<String> = (1..=13).map(|i| format!("S{i:02}")).collect();
        names.push("Outros".into());
        let values: Vec<f64> = (1..=14).map(f64::from).collect();
        let df = df!("x" => &names, "y" => &values, "s" => vec!["a"; 14]).unwrap();
        let svg = draw(&sample(ChartType::Pie, &["y"]), &df, 120., 80.).unwrap();
        let shown: Vec<_> = texts(&svg).into_iter().map(|t| t.3).collect();
        assert!(shown.contains(&"Outros".to_string()) && shown.contains(&"Outros (3)".to_string()), "{shown:?}");
        // Formas aceitam mais de 32 categorias (agrupadas); colunas mantêm o limite.
        let names: Vec<String> = (1..=40).map(|i| format!("C{i:02}")).collect();
        let values: Vec<f64> = (1..=40).map(f64::from).collect();
        let df = df!("x" => &names, "y" => &values, "s" => vec!["a"; 40]).unwrap();
        for kind in [ChartType::Pie, ChartType::Doughnut, ChartType::Funnel, ChartType::Pyramid] {
            let svg = draw(&sample(kind, &["y"]), &df, 120., 80.).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(svg.contains("Outros (29)"), "{kind:?}");
        }
        let mut column = sample(ChartType::Column, &["y"]);
        column.series_field.clear();
        assert_eq!(draw(&column, &df, 120., 80.).unwrap_err().code(), "chartTooManyMembers");
    }

    #[test]
    fn chart_font_list_matches_the_report_body() {
        let body: Vec<String> = crate::render::FALLBACK_FONTS.iter().map(|f| if f.contains(' ') { format!("'{f}'") } else { f.to_string() }).collect();
        assert_eq!(FONT, body.join(", "));
    }

    #[test]
    fn long_vertical_category_labels_are_cut_inside_their_own_category_in_all_18_types() {
        use ChartType::*;
        let long1 = format!("{}xxx", "Linha de produtos industriais de alto desempenho para clientes corporativos do Sul");
        let long2 = format!("Sudeste {}", "a".repeat(78));
        assert_eq!((long1.chars().count(), long2.chars().count()), (85, 86));
        let x = [long1.as_str(), long2.as_str(), "Curto"];
        let df = df!("x" => x, "s" => ["a"; 3], "y" => [3., 5., 4.], "lo" => [1., 2., 2.], "hi" => [6., 8., 7.], "op" => [2., 4., 5.]).unwrap();
        let vertical = [Column, StackedColumn, PercentColumn, Line, SmoothLine, SteppedLine, LineMarkers, Area, SmoothArea,
                        StackedArea, PercentArea, Range, SmoothRange, RangeColumn, Stock, Candlestick, ErrorBar, BoxPlot];
        for kind in vertical {
            let fields: &[&str] = match kind.value_roles().map(<[_]>::len) {
                Some(2) => &["lo", "hi"], Some(3) => &["y", "lo", "hi"], Some(4) => &["op", "hi", "lo", "y"], _ => &["y"],
            };
            let mut spec = sample(kind, fields);
            spec.series_field.clear();
            let svg = draw(&spec, &df, 120., 80.).unwrap();
            let (w, _) = canvas(120., 80.);
            let mut labels: Vec<_> = texts(&svg).into_iter()
                .filter(|t| t.3 == "Curto" || (t.3.ends_with('…') && (long1.starts_with(t.3.trim_end_matches('…')) || long2.starts_with(t.3.trim_end_matches('…')))))
                .collect();
            assert_eq!(labels.len(), 3, "{kind:?}: todas as categorias identificadas: {labels:?}");
            labels.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut right_edge = 0.;
            for (x, _, fs, text) in &labels {
                let half = text_width(text, *fs) / 2.;
                assert!(x - half >= right_edge - 0.01 && x + half <= w, "{kind:?}: '{text}' em {x} invade a vizinha ou a borda");
                right_edge = x + half;
            }
        }
    }

    #[test]
    fn high_below_low_is_reported_without_blocking_the_chart() {
        let df = df!("x" => ["A", "B", "C"], "s" => ["a"; 3], "lo" => [5., 1., 9.], "hi" => [2., 3., 4.], "op" => [3., 2., 5.], "y" => [3., 2., 5.]).unwrap();
        for (kind, fields) in [(ChartType::Range, &["lo", "hi"][..]), (ChartType::RangeBar, &["lo", "hi"]),
                               (ChartType::Stock, &["op", "hi", "lo", "y"]), (ChartType::Candlestick, &["op", "hi", "lo", "y"])] {
            let (svg, notes) = draw_full(&sample(kind, fields), &df, 0., 0., None).unwrap();
            assert!(svg.contains("<path") || svg.contains("<rect"));
            assert_eq!(notes.len(), 1, "{kind:?}");
            assert_eq!(notes[0].code(), "chartInvertedRange");
            assert!(notes[0].to_string().starts_with("máximo menor que o mínimo em 'A' (2 < 5), 2 ocorrência(s)"), "{}", notes[0]);
        }
        let ok = df!("x" => ["A"], "s" => ["a"], "lo" => [1.], "hi" => [2.]).unwrap();
        assert!(draw_full(&sample(ChartType::Range, &["lo", "hi"]), &ok, 0., 0., None).unwrap().1.is_empty());
    }

    #[test]
    fn palette_keeps_the_same_color_per_category_across_filtered_variations() {
        let full = df!("x" => ["Licença", "Mouse", "Teclado", "Mouse", "Teclado"], "y" => [1., 2., 3., 4., 5.], "s" => ["a"; 5]).unwrap();
        let spec = sample(ChartType::Pie, &["y"]);
        let palette = palette_keys(&spec, &full).unwrap();
        // Sem "Licença" no subconjunto, Mouse e Teclado mantêm as cores da ordem global.
        let subset = df!("x" => ["Teclado", "Mouse"], "y" => [3., 2.], "s" => ["a"; 2]).unwrap();
        let fills = |svg: &str| svg.split("<path d='").skip(1).filter_map(|p| p.split("fill='").nth(1)?.split('\'').next().map(String::from)).collect::<Vec<_>>();
        let (svg, _) = draw_full(&spec, &subset, 0., 0., Some(&palette)).unwrap();
        assert_eq!(fills(&svg), [COLORS[2], COLORS[1]]);
        // Séries: a mesma regra pela ordem global dos grupos.
        let mut column = sample(ChartType::Column, &["y"]);
        column.category_field = "s".into();
        column.series_field = "x".into();
        let palette = palette_keys(&column, &full).unwrap();
        let (svg, _) = draw_full(&column, &subset, 0., 0., Some(&palette)).unwrap();
        let rects: Vec<_> = svg.split("<rect ").skip(1).filter_map(|r| r.split("fill='").nth(1)?.split('\'').next().map(String::from)).collect();
        assert!(rects.contains(&COLORS[2].to_string()) && rects.contains(&COLORS[1].to_string()) && !rects.contains(&COLORS[0].to_string()), "{rects:?}");
        // Sem paleta (gráfico sem filtro), a ordem local continua.
        assert_eq!(fills(&draw(&spec, &subset, 0., 0.).unwrap()), [COLORS[0], COLORS[1]]);
    }

    #[test]
    fn placeholder_names_the_missing_role_values() {
        let spec = sample(ChartType::Stock, &["y"]);
        let svg = placeholder(&spec, 120., 80.);
        assert!(svg.contains("abertura, máximo, mínimo, fechamento"), "{svg}");
    }
}

