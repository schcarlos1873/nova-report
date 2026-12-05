//! Gráficos renderizados como SVG determinístico (preview, PDF e CLI usam o mesmo caminho).
//! Categorias e séries seguem a ordem de primeira ocorrência na consulta; categorias
//! numéricas (dispersão, bolhas, polar) são posicionadas pelo próprio valor.
use nova_domain::report::{ChartSpec, ChartType, MatrixAggregate};
use std::f64::consts::{PI, TAU};
use polars::prelude::{AnyValue, Column, DataFrame};
use std::collections::BTreeSet;
use std::fmt::Write;

/// As seis primeiras cores distinguem séries; as demais só são usadas por fatias de formas.
const COLORS: [&str; 12] = [
    "#0072B2", "#D55E00", "#009E73", "#CC79A7", "#7057A3", "#665C32",
    "#E69F00", "#56B4E9", "#882255", "#44AA99", "#A6761D", "#888888",
];
const MAX_SERIES: usize = 6;
const MAX_CATEGORIES: usize = 32;
/// Pontos distintos de X em dispersão/bolhas/polar.
const MAX_POINTS: usize = 1000;

struct ChartData {
    categories: Vec<Vec<Option<String>>>,
    series: Vec<String>,
    /// Colunas consecutivas por série: 1, a aridade do tipo ou 6 no box plot
    /// (mín, Q1, mediana, Q3, máx, média).
    stride: usize,
    points: Vec<Vec<Option<f64>>>,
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
        c.iter().map(|k| k.as_deref().unwrap_or("(sem valor)")).collect::<Vec<_>>().join(" / ")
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

fn member<T: PartialEq>(
    keys: &mut Vec<T>,
    key: T,
    limit: usize,
    axis: &str,
) -> Result<usize, String> {
    if let Some(i) = keys.iter().position(|k| *k == key) {
        return Ok(i);
    }
    if keys.len() >= limit {
        return Err(format!("mais de {limit} {axis}; filtre a consulta"));
    }
    keys.push(key);
    Ok(keys.len() - 1)
}

fn cell(column: &Column, row: usize) -> Result<AnyValue<'_>, String> {
    column.get(row).map_err(|e| e.to_string())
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
                .map(|depth| {
                    paths
                        .iter()
                        .position(|p| p[..depth] == paths[i][..depth])
                        .unwrap()
                })
                .collect::<Vec<_>>()
        });
    }
    indices
}

fn aggregate(spec: &ChartSpec, df: &DataFrame) -> Result<ChartData, String> {
    use MatrixAggregate::*;
    let field = |name: &str| {
        df.column(name)
            .map_err(|_| format!("campo '{name}' ausente em '{}'", spec.data_source))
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
    let mut measures = vec![(
        field(&spec.value_field)?,
        spec.aggregate,
        &spec.value_caption,
    )];
    for value in &spec.additional_values {
        measures.push((field(&value.field)?, value.aggregate, &value.caption));
    }
    let kind = spec.chart_type;
    let roles = kind.value_roles();
    let is_box = kind == ChartType::BoxPlot;
    if let Some(roles) = roles {
        if roles.len() != measures.len() {
            return Err(format!("este tipo exige {} valor(es): {}", roles.len(), roles.join(", ")));
        }
    } else if measures.len() > MAX_SERIES {
        return Err(format!("mais de {MAX_SERIES} séries; reduza o número de valores"));
    }
    if kind.single_series() && (measures.len() > 1 || !series_fields.is_empty()) {
        return Err("gráficos de forma aceitam um único valor e nenhum grupo de série".into());
    }
    if kind.numeric_category() && category_fields.len() != 1 {
        return Err("informe exatamente um campo de categoria numérico".into());
    }
    let group_limit = if roles.is_some() { MAX_SERIES } else { MAX_SERIES / measures.len() };
    let category_limit = if kind.numeric_category() {
        MAX_POINTS
    } else if kind.single_series() {
        COLORS.len()
    } else {
        MAX_CATEGORIES
    };
    let path = |columns: &[&Column], row| {
        columns
            .iter()
            .map(|col| cell(col, row).map(key))
            .collect::<Result<Vec<_>, _>>()
    };
    let mut categories = Vec::new();
    let mut series = Vec::new();
    let mut buckets = Vec::new();
    for row in 0..df.height() {
        let i = member(
            &mut categories,
            path(&category_fields, row)?,
            category_limit,
            if kind.single_series() { "fatias" } else { "categorias" },
        )?;
        let group = member(
            &mut series,
            path(&series_fields, row)?,
            group_limit,
            "grupos de série",
        )?;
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
                        .ok_or_else(|| {
                            format!(
                                "'{}': esperado número finito na linha {}",
                                measure.name(),
                                row + 1
                            )
                        })?;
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
                        return Err(format!(
                            "agregação fora da escala numérica: {}",
                            measure.name()
                        ));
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
    let caption = |(col, _, caption): &(&Column, MatrixAggregate, &String)| {
        if caption.is_empty() { col.name().to_string() } else { caption.to_string() }
    };
    for index in series_order {
        let group = &series[index];
        if roles.is_some() {
            let parts: Vec<String> = group.iter().map(|k| k.clone().unwrap_or_else(|| "(sem valor)".into())).collect();
            labels.push(if parts.is_empty() { caption(&measures[0]) } else { parts.join(" / ") });
            continue;
        }
        for (col, _, caption) in &measures {
            let mut parts: Vec<&str> = group
                .iter()
                .map(|k| k.as_deref().unwrap_or("(sem valor)"))
                .collect();
            if parts.is_empty() || measures.len() > 1 {
                parts.push(if caption.is_empty() {
                    col.name().as_str()
                } else {
                    caption.as_str()
                });
            }
            labels.push(parts.join(" / "));
        }
    }
    Ok(ChartData {
        categories: category_order
            .into_iter()
            .map(|i| categories[i].clone())
            .collect(),
        series: labels,
        stride: if is_box { 6 } else { measures.len().min(roles.map_or(1, <[_]>::len)) },
        points,
    })
}

fn clean(label: &str, max_chars: usize) -> String {
    let mut short: String = label.chars().filter(|c| !c.is_control()).take(max_chars).collect();
    if label.chars().count() > max_chars {
        short.push('…');
    }
    short.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn text(svg: &mut String, x: f64, y: f64, label: &str, max_chars: usize) {
    write!(svg, "<text x='{x:.2}' y='{y:.2}'>{}</text>", clean(label, max_chars)).unwrap();
}

fn text_at(svg: &mut String, x: f64, y: f64, label: &str, max_chars: usize, anchor: &str) {
    write!(svg, "<text x='{x:.2}' y='{y:.2}' text-anchor='{anchor}'>{}</text>", clean(label, max_chars)).unwrap();
}

/// Número legível e estável (sem ruído de ponto flutuante como 0.30000000000000004).
fn num(v: f64) -> String {
    let a = v.abs();
    if v == 0. {
        return "0".into();
    }
    if a >= 1e9 || a < 1e-3 {
        return format!("{v:.2e}");
    }
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// Escala "redonda" (passos 1, 2, 2,5, 5 × 10ⁿ) que cobre [lo, hi].
struct Scale {
    lo: f64,
    hi: f64,
    ticks: Vec<f64>,
}

fn scale(mut lo: f64, mut hi: f64) -> Result<Scale, String> {
    if !(hi - lo).is_finite() {
        return Err("valores fora da escala numérica do gráfico".into());
    }
    if lo == hi {
        let d = if lo == 0. { 1. } else { lo.abs() * 0.1 };
        (lo, hi) = (lo - d, hi + d);
    }
    let raw = (hi - lo) / 5.;
    let mag = 10_f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let step = mag * [1., 2., 2.5, 5., 10.].into_iter().find(|&n| norm <= n).unwrap_or(10.);
    let (lo, hi) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    let n = ((hi - lo) / step).round().min(20.) as usize;
    Ok(Scale { lo, hi, ticks: (0..=n).map(|k| lo + k as f64 * step).collect() })
}

impl Scale {
    fn t(&self, v: f64) -> f64 {
        (v - self.lo) / (self.hi - self.lo)
    }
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
    write!(svg, "<rect x='{:.2}' y='{:.2}' width='{:.2}' height='{:.2}' {attrs}/>",
        a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs()).unwrap();
}

const LEFT: f64 = 76.;
const RIGHT: f64 = 624.;
const TOP: f64 = 38.;
const BOTTOM: f64 = 248.;

/// Quadro tracejado desenhado no lugar de um gráfico ainda não configurado (só no preview:
/// a exportação para PDF/Typst é bloqueada pela validação). Proporção da caixa do elemento.
pub(super) fn placeholder(spec: &ChartSpec, width_mm: f64, height_mm: f64) -> String {
    let w = 640.;
    let h = if width_mm > 0. && height_mm > 0. { (w * height_mm / width_mm).clamp(80., 1280.) } else { 345. };
    let (cx, cy) = (w / 2., h / 2.);
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h:.0}' viewBox='0 0 {w} {h:.0}'>\
         <rect x='4' y='4' width='{:.0}' height='{:.0}' rx='8' fill='#F8FAFC' stroke='#94A3B8' stroke-width='3' stroke-dasharray='14 10'/>\
         <g font-family='sans-serif' fill='#475569' text-anchor='middle'>",
        w - 8., h - 8.
    );
    let title = if spec.title.trim().is_empty() { "Gráfico" } else { spec.title.as_str() };
    write!(svg, "<text x='{cx}' y='{:.0}' font-size='26' font-weight='bold'>{}</text>", cy - 8., clean(title, 40)).unwrap();
    write!(svg, "<text x='{cx}' y='{:.0}' font-size='20'>Configure o gráfico: consulta, categoria e valor</text>", cy + 24.).unwrap();
    svg.push_str("</g></svg>");
    svg
}

pub(super) fn draw(spec: &ChartSpec, df: &DataFrame) -> Result<String, String> {
    use ChartType::*;
    let data = aggregate(spec, df)?;
    let kind = spec.chart_type;
    let horizontal = matches!(kind, Bar | StackedBar | PercentBar | RangeBar);
    let radial = kind.single_series() || matches!(kind, Polar | Radar);
    let extra = if horizontal || radial || kind.numeric_category() {
        0
    } else {
        14 * data.categories.first().map_or(0, |path| path.len().saturating_sub(1))
    };
    let legend: Vec<String> = if kind.single_series() {
        (0..data.categories.len()).map(|i| data.category_label(i)).collect()
    } else {
        data.series.clone()
    };
    let rows = if spec.legend { legend.len().div_ceil(3) } else { 0 };
    let height = (306 + extra + 16 * rows.max(2)).max(345);
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='640' height='{height}' viewBox='0 0 640 {height}'><g font-family='sans-serif' font-size='12' fill='#223'>"
    );
    text(&mut svg, 8., 16., &spec.title, 65);
    if data.points.iter().flatten().all(Option::is_none) {
        text(&mut svg, 60., 150., "Sem dados", 20);
        svg.push_str("</g></svg>");
        return Ok(svg);
    }
    match kind {
        Pie | ExplodedPie | Doughnut | ExplodedDoughnut => draw_pie(&mut svg, spec, &data)?,
        Funnel | Pyramid => draw_funnel(&mut svg, spec, &data)?,
        Polar | Radar => draw_polar(&mut svg, spec, &data)?,
        Scatter | Bubble => draw_scatter(&mut svg, spec, &data)?,
        _ => draw_cartesian(&mut svg, spec, &data, extra as f64)?,
    }
    if spec.legend {
        for (j, name) in legend.iter().enumerate() {
            let x = (j % 3) * 210 + 8;
            let y = (j / 3) * 16 + 306 + extra;
            write!(svg, "<rect x='{x}' y='{}' width='10' height='10' fill='{}'/>", y - 9, COLORS[j % COLORS.len()]).unwrap();
            text(&mut svg, (x + 15) as f64, y as f64, name, 26);
        }
    }
    svg.push_str("</g></svg>");
    Ok(svg)
}

fn draw_cartesian(svg: &mut String, spec: &ChartSpec, data: &ChartData, extra: f64) -> Result<(), String> {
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
    let sc = scale(lo, hi)?;

    let (cat0, cat1) = if horizontal { (TOP, BOTTOM) } else { (LEFT, RIGHT) };
    let step = (cat1 - cat0) / n as f64;
    let center = |i: usize| cat0 + (i as f64 + 0.5) * step;
    let val = |v: f64| if horizontal { LEFT + sc.t(v) * (RIGHT - LEFT) } else { BOTTOM - sc.t(v) * (BOTTOM - TOP) };
    let pt = |c: f64, v: f64| if horizontal { (v, c) } else { (c, v) };

    // Grade, eixos e rótulos de escala.
    let anchor = val(if sc.lo <= 0. && sc.hi >= 0. { 0. } else { sc.lo });
    svg.push_str("<g stroke='#e3e8ee'>");
    for &tick in &sc.ticks {
        let p = val(tick);
        line(svg, pt(cat0, p), pt(cat1, p), "#e3e8ee", 1.);
    }
    svg.push_str("</g>");
    write!(svg, "<path d='{}' fill='none' stroke='#667788'/>",
        if horizontal { format!("M{LEFT} {TOP}V{BOTTOM} M{anchor:.2} {TOP}V{BOTTOM}") }
        else { format!("M{LEFT} {TOP}V{BOTTOM} M{LEFT} {anchor:.2}H{RIGHT}") }).unwrap();
    let suffix = if percent { "%" } else { "" };
    for &tick in &sc.ticks {
        let label = format!("{}{suffix}", num(tick));
        if horizontal { text_at(svg, val(tick), BOTTOM + 14., &label, 12, "middle") }
        else { text_at(svg, LEFT - 4., val(tick) + 4., &label, 12, "end") }
    }
    let every = n.div_ceil(if horizontal { 16 } else { 8 });
    for i in (0..n).step_by(every) {
        if horizontal {
            text_at(svg, LEFT - 4., center(i) + 4., &data.category_label(i), 10, "end");
            continue;
        }
        let path = &data.categories[i];
        if path.is_empty() {
            text_at(svg, center(i), 266., "Total", 8, "middle");
        }
        for (level, name) in path.iter().enumerate() {
            text_at(svg, center(i), 266. + 14. * level as f64, name.as_deref().unwrap_or("(sem valor)"), 8, "middle");
        }
    }
    let (top_title, bottom_title) = if horizontal { (&spec.category_title, &spec.value_title) } else { (&spec.value_title, &spec.category_title) };
    text(svg, 8., 32., top_title, 70);
    text(svg, LEFT, if horizontal { 280. } else { 285. + extra }, bottom_title, 70);

    // Faixa de cada série dentro da categoria (lado a lado).
    let slot = |i: usize, j: usize, shared: bool| {
        if shared {
            return (center(i) - step * 0.4, center(i) + step * 0.4);
        }
        let w = step * 0.8 / s as f64;
        let left = center(i) - step * 0.4 + j as f64 * w;
        (left, left + w)
    };
    let mut labels = vec![];
    for j in 0..s {
        let color = COLORS[j];
        if columns {
            for i in 0..n {
                let Some((a, b, shown)) = spans[i][j] else { continue };
                let (c0, c1) = slot(i, j, stacked || percent);
                rect(svg, pt(c0, val(a)), pt(c1, val(b)), &format!("fill='{color}'"));
                let mid = if stacked || percent { (a + b) / 2. } else { b };
                labels.push((pt((c0 + c1) / 2., val(mid)), format!("{}{suffix}", num(shown))));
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
                            let fill = if close < open { color } else { "#fff" };
                            rect(svg, p(x - w, open), p(x + w, close), &format!("fill='{fill}' stroke='{color}'"));
                        }
                        labels.push((p(x, high), num(close)));
                    }
                    ErrorBar => {
                        let (Some(value), Some(lower), Some(upper)) = (v(0), v(1), v(2)) else { continue };
                        line(svg, p(x, lower), p(x, upper), color, 1.5);
                        line(svg, p(x - w / 2., lower), p(x + w / 2., lower), color, 1.5);
                        line(svg, p(x - w / 2., upper), p(x + w / 2., upper), color, 1.5);
                        let (mx, my) = p(x, value);
                        marker(svg, mx, my, 3.5, color);
                        labels.push((p(x, upper), num(value)));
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
                        labels.push((p(x, max), num(median)));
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
                if area || range {
                    let mut bases: Vec<_> = run.iter().map(|&(i, (a, _, _))| pt(center(i), val(a))).collect();
                    bases.reverse();
                    let back = path(curve, &bases).replacen('M', "L", 1);
                    write!(svg, "<path d='{} {back} Z' fill='{color}' fill-opacity='{}'/>", path(curve, &tops), if range { ".35" } else { ".25" }).unwrap();
                    if range {
                        bases.reverse();
                        write!(svg, "<path d='{}' fill='none' stroke='{color}'/>", path(curve, &bases)).unwrap();
                    }
                }
                write!(svg, "<path d='{}' fill='none' stroke='{color}' stroke-width='2'/>", path(curve, &tops)).unwrap();
                for (&(_, (_, _, shown)), &(x, y)) in run.iter().zip(&tops) {
                    if kind == LineMarkers || run.len() == 1 {
                        marker(svg, x, y, 3., color);
                    }
                    labels.push(((x, y), format!("{}{suffix}", num(shown))));
                }
            }
        }
    }
    if spec.data_labels {
        svg.push_str("<g text-anchor='middle' font-size='10'>");
        for ((x, y), label) in labels {
            let (x, y) = if horizontal { (x + 14., y + 3.) } else { (x, y - 4.) };
            text(svg, x, y, &label, 14);
        }
        svg.push_str("</g>");
    }
    Ok(())
}

fn numeric_x(data: &ChartData) -> Result<Vec<Option<f64>>, String> {
    data.categories
        .iter()
        .map(|c| match c.first().cloned().flatten() {
            None => Ok(None),
            Some(k) => k.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some)
                .ok_or_else(|| format!("categoria '{k}' não é numérica; este tipo usa a categoria como coordenada")),
        })
        .collect()
}

fn draw_scatter(svg: &mut String, spec: &ChartSpec, data: &ChartData) -> Result<(), String> {
    let bubble = spec.chart_type == ChartType::Bubble;
    let xs = numeric_x(data)?;
    let s = data.series.len();
    let points: Vec<(usize, f64, usize, f64, f64)> = xs
        .iter()
        .enumerate()
        .filter_map(|(i, x)| x.map(|x| (i, x)))
        .flat_map(|(i, x)| (0..s).filter_map(move |j| {
            let y = data.value(i, j, 0)?;
            let size = if bubble { data.value(i, j, 1)? } else { 0. };
            Some((i, x, j, y, size))
        }))
        .collect();
    if let Some(p) = points.iter().find(|p| p.4 < 0.) {
        return Err(format!("tamanho negativo de bolha ({}) não é representável", num(p.4)));
    }
    if points.is_empty() {
        text(svg, 60., 150., "Sem dados", 20);
        return Ok(());
    }
    let fold = |f: fn(&(usize, f64, usize, f64, f64)) -> f64| points.iter().map(f).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    let (sx, sy) = { let (a, b) = fold(|p| p.1); let (c, d) = fold(|p| p.3); (scale(a, b)?, scale(c, d)?) };
    let max_size = points.iter().map(|p| p.4).fold(0., f64::max);
    let px = |x: f64| LEFT + sx.t(x) * (RIGHT - LEFT);
    let py = |y: f64| BOTTOM - sy.t(y) * (BOTTOM - TOP);
    for &t in &sx.ticks {
        line(svg, (px(t), TOP), (px(t), BOTTOM), "#e3e8ee", 1.);
        text_at(svg, px(t), BOTTOM + 14., &num(t), 10, "middle");
    }
    for &t in &sy.ticks {
        line(svg, (LEFT, py(t)), (RIGHT, py(t)), "#e3e8ee", 1.);
        text_at(svg, LEFT - 4., py(t) + 4., &num(t), 12, "end");
    }
    write!(svg, "<path d='M{LEFT} {TOP}V{BOTTOM}H{RIGHT}' fill='none' stroke='#667788'/>").unwrap();
    text(svg, 8., 32., &spec.value_title, 70);
    text(svg, LEFT, 285., &spec.category_title, 70);
    for &(_, x, j, y, size) in &points {
        let r = if bubble && max_size > 0. { 3. + 19. * (size / max_size).sqrt() } else { 3.5 };
        write!(svg, "<circle cx='{:.2}' cy='{:.2}' r='{r:.2}' fill='{}' fill-opacity='{}'/>", px(x), py(y), COLORS[j], if bubble { ".55" } else { "1" }).unwrap();
    }
    if spec.data_labels {
        svg.push_str("<g text-anchor='middle' font-size='10'>");
        for &(_, x, _, y, size) in &points {
            text(svg, px(x), py(y) - 6., &num(if bubble { size } else { y }), 14);
        }
        svg.push_str("</g>");
    }
    Ok(())
}

fn draw_polar(svg: &mut String, spec: &ChartSpec, data: &ChartData) -> Result<(), String> {
    let radar = spec.chart_type == ChartType::Radar;
    let (cx, cy, radius) = (320., 165., 105.);
    let n = data.categories.len();
    let angles: Vec<Option<f64>> = if radar {
        (0..n).map(|i| Some(TAU * i as f64 / n as f64)).collect()
    } else {
        numeric_x(data)?.into_iter().map(|x| x.map(|d| d.rem_euclid(360.).to_radians())).collect()
    };
    let values: Vec<f64> = data.points.iter().flatten().flatten().copied().collect();
    let sc = scale(values.iter().copied().fold(0., f64::min), values.iter().copied().fold(f64::NEG_INFINITY, f64::max))?;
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
            write!(svg, "<circle cx='{cx}' cy='{cy}' r='{:.2}' fill='none' stroke='#e3e8ee'/>", sc.t(tick) * radius).unwrap();
        }
        let (x, y) = at(0., tick);
        text(svg, x + 3., y + 4., &num(tick), 10);
    }
    let spokes: Vec<(f64, String)> = if radar {
        (0..n).map(|i| (TAU * i as f64 / n as f64, data.category_label(i))).collect()
    } else {
        (0..12).map(|k| ((k as f64 * 30.).to_radians(), format!("{}°", k * 30))).collect()
    };
    for (a, label) in spokes {
        line(svg, (cx, cy), at(a, sc.hi), "#c9d2dc", 1.);
        let anchor = if a.sin() > 0.1 { "start" } else if a.sin() < -0.1 { "end" } else { "middle" };
        let r = radius + 10.;
        text_at(svg, cx + r * a.sin(), cy - r * a.cos() + 4., &label, 12, anchor);
    }
    let mut labels = vec![];
    for j in 0..data.series.len() {
        let color = COLORS[j];
        let mut pts: Vec<(f64, f64, f64)> = (0..n).filter_map(|i| Some((angles[i]?, data.value(i, j, 0)?, i as f64))).collect();
        if !radar {
            pts.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        let xy: Vec<_> = pts.iter().map(|&(a, v, _)| at(a, v)).collect();
        if xy.is_empty() {
            continue;
        }
        if radar && pts.len() == n {
            write!(svg, "<path d='{} Z' fill='{color}' fill-opacity='.15' stroke='{color}' stroke-width='2'/>", path(Curve::Straight, &xy)).unwrap();
        } else {
            write!(svg, "<path d='{}' fill='none' stroke='{color}' stroke-width='2'/>", path(Curve::Straight, &xy)).unwrap();
        }
        for (&(x, y), &(_, v, _)) in xy.iter().zip(&pts) {
            marker(svg, x, y, 3., color);
            labels.push((x, y, num(v)));
        }
    }
    if spec.data_labels {
        svg.push_str("<g text-anchor='middle' font-size='10'>");
        for (x, y, l) in labels {
            text(svg, x, y - 5., &l, 14);
        }
        svg.push_str("</g>");
    }
    Ok(())
}

/// Valores das fatias; negativos não têm representação em formas.
fn slices(data: &ChartData) -> Result<Vec<Option<f64>>, String> {
    (0..data.categories.len())
        .map(|i| match data.value(i, 0, 0) {
            Some(v) if v < 0. => Err(format!("'{}' tem valor negativo ({}); formas exigem valores ≥ 0", data.category_label(i), num(v))),
            v => Ok(v.filter(|&v| v > 0.)),
        })
        .collect()
}

fn slice_path(cx: f64, cy: f64, r0: f64, r1: f64, a0: f64, a1: f64) -> String {
    if a1 - a0 >= TAU - 1e-9 {
        return format!("{} {}", slice_path(cx, cy, r0, r1, a0, a0 + PI), slice_path(cx, cy, r0, r1, a0 + PI, a1));
    }
    let p = |r: f64, a: f64| (cx + r * a.sin(), cy - r * a.cos());
    let large = u8::from(a1 - a0 > PI);
    let ((x0, y0), (x1, y1)) = (p(r1, a0), p(r1, a1));
    if r0 == 0. {
        format!("M{cx:.2} {cy:.2} L{x0:.2} {y0:.2} A{r1} {r1} 0 {large} 1 {x1:.2} {y1:.2} Z")
    } else {
        let ((x2, y2), (x3, y3)) = (p(r0, a1), p(r0, a0));
        format!("M{x0:.2} {y0:.2} A{r1} {r1} 0 {large} 1 {x1:.2} {y1:.2} L{x2:.2} {y2:.2} A{r0} {r0} 0 {large} 0 {x3:.2} {y3:.2} Z")
    }
}

fn draw_pie(svg: &mut String, spec: &ChartSpec, data: &ChartData) -> Result<(), String> {
    use ChartType::*;
    let values = slices(data)?;
    let total: f64 = values.iter().flatten().sum();
    if total <= 0. {
        text(svg, 60., 150., "Sem dados", 20);
        return Ok(());
    }
    let (cx, cy, r) = (320., 160., 110.);
    let r0 = if matches!(spec.chart_type, Doughnut | ExplodedDoughnut) { r * 0.55 } else { 0. };
    let explode = if matches!(spec.chart_type, ExplodedPie | ExplodedDoughnut) && values.iter().flatten().count() > 1 { 8. } else { 0. };
    let mut a = 0.;
    let mut labels = vec![];
    for (i, v) in values.iter().enumerate() {
        let Some(v) = *v else { continue };
        let sweep = v / total * TAU;
        let mid = a + sweep / 2.;
        let (dx, dy) = (explode * mid.sin(), -explode * mid.cos());
        write!(svg, "<path d='{}' fill='{}' stroke='#fff'/>", slice_path(cx + dx, cy + dy, r0, r, a, a + sweep), COLORS[i % COLORS.len()]).unwrap();
        if v / total >= 0.04 {
            let lr = if r0 > 0. { (r0 + r) / 2. } else { r * 0.65 };
            labels.push((cx + dx + lr * mid.sin(), cy + dy - lr * mid.cos() + 4., format!("{}%", num((v / total * 1000.).round() / 10.))));
        }
        a += sweep;
    }
    if spec.data_labels {
        svg.push_str("<g text-anchor='middle' font-size='11' fill='#fff' font-weight='bold'>");
        for (x, y, l) in labels {
            text(svg, x, y, &l, 8);
        }
        svg.push_str("</g>");
    }
    Ok(())
}

fn draw_funnel(svg: &mut String, spec: &ChartSpec, data: &ChartData) -> Result<(), String> {
    let values = slices(data)?;
    let (cx, top, h, width) = (320., 40., 240., 400.);
    let n = values.len();
    let total: f64 = values.iter().flatten().sum();
    let max = values.iter().flatten().copied().fold(0., f64::max);
    if total <= 0. {
        text(svg, 60., 150., "Sem dados", 20);
        return Ok(());
    }
    let mut labels = vec![];
    if spec.chart_type == ChartType::Funnel {
        // Funil: largura proporcional ao valor, segmentos de mesma altura.
        let seg = h / n as f64;
        let w = |i: usize| values.get(i).copied().flatten().unwrap_or(0.) / max * width;
        for i in 0..n {
            let Some(v) = values[i] else { continue };
            let (y0, y1) = (top + i as f64 * seg, top + (i + 1) as f64 * seg - 2.);
            let (w0, w1) = (w(i), if i + 1 < n { w(i + 1) } else { w(i) * 0.6 });
            write!(svg, "<path d='M{:.2} {y0:.2}H{:.2}L{:.2} {y1:.2}H{:.2}Z' fill='{}'/>",
                cx - w0 / 2., cx + w0 / 2., cx + w1 / 2., cx - w1 / 2., COLORS[i % COLORS.len()]).unwrap();
            labels.push(((y0 + y1) / 2. + 4., i, v));
        }
    } else {
        // Pirâmide: altura proporcional ao valor; a primeira categoria fica na base.
        let half = |y: f64| (y - top) / h * width / 2.;
        let mut acc = 0.;
        for i in 0..n {
            let Some(v) = values[i] else { continue };
            let y0 = top + h - acc / total * h;
            acc += v;
            let y1 = top + h - acc / total * h;
            let (yb, yt) = (y0 - 1., (y1 + 1.).min(y0 - 1.));
            write!(svg, "<path d='M{:.2} {yt:.2}H{:.2}L{:.2} {yb:.2}H{:.2}Z' fill='{}'/>",
                cx - half(yt), cx + half(yt), cx + half(yb), cx - half(yb), COLORS[i % COLORS.len()]).unwrap();
            labels.push(((y0 + y1) / 2. + 4., i, v));
        }
    }
    if spec.data_labels {
        for (y, i, v) in labels {
            text(svg, cx + width / 2. + 8., y, &format!("{}: {}", data.category_label(i), num(v)), 24);
        }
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
        assert!(draw(&spec(), &df).unwrap_err().contains("'y'"));
        let indexes: Vec<_> = (0..33).collect();
        let df = df!("x" => &indexes, "y" => &indexes, "s" => &indexes).unwrap();
        assert!(
            draw(&spec(), &df)
                .unwrap_err()
                .contains("6 grupos de série")
        );
        let mut single = spec();
        single.series_field.clear();
        assert!(draw(&single, &df).unwrap_err().contains("32 categorias"));
        assert!(
            draw(&single, &df.slice(0, 0))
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
            let svg = draw(&spec, &df).unwrap();
            assert!(svg.contains("&lt;") && svg.contains("&amp;"));
            assert_eq!(svg, draw(&spec, &df).unwrap());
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
            let svg = draw(&spec, &df).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
            assert!(!svg.contains("NaN") && !svg.contains("inf"), "{kind:?}");
            assert!(svg.contains("<path") || svg.contains("<rect") || svg.contains("<circle"), "{kind:?}");
            assert_eq!(svg, draw(&spec, &df).unwrap(), "{kind:?}");
            if let Ok(dir) = std::env::var("NOVA_CHART_DUMP") {
                std::fs::write(format!("{dir}/{kind:?}.svg"), &svg).unwrap();
            }
        }
    }

    #[test]
    fn stacked_and_percent_accumulate_per_category() {
        let df = df!("x" => ["A","A"], "s" => ["p","q"], "y" => [1., 3.]).unwrap();
        assert!(draw(&sample(ChartType::PercentColumn, &["y"]), &df).unwrap().contains(">100%<"));
        let mut spec = sample(ChartType::PercentColumn, &["y"]);
        spec.data_labels = true;
        let svg = draw(&spec, &df).unwrap();
        assert!(svg.contains(">25%<") && svg.contains(">75%<"));
        spec.chart_type = ChartType::StackedBar;
        let svg = draw(&spec, &df).unwrap();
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
        assert!(draw(&sample(ChartType::Pie, &["y"]), &df).unwrap_err().contains("negativo"));
        assert!(draw(&sample(ChartType::Scatter, &["y"]), &df).unwrap_err().contains("não é numérica"));
        let mut multi = sample(ChartType::Doughnut, &["y"]);
        multi.series_field = "s".into();
        assert!(draw(&multi, &df).is_err());
        assert!(draw(&sample(ChartType::Stock, &["y"]), &df).unwrap_err().contains("4 valor"));
        let full = df!("x" => ["A"], "y" => [5.], "s" => ["a"]).unwrap();
        assert!(draw(&sample(ChartType::ExplodedPie, &["y"]), &full).unwrap().contains(" A110 110"));
    }
}
