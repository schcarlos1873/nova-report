//! Geometria do código de barras: plot neutro do codificador → formas em mm
//! (SRS RF-BC-EL-08, RF-BC-HRT-*, RF-BC-ROT-*). Pura e determinística: sem I/O nem Typst.
//!
//! As coordenadas são relativas ao canto superior esquerdo do "quadro interno": a caixa
//! do elemento antes da rotação (para 90°/270°, largura e altura trocadas).

use nova_domain::barcode::{BarcodePlot, SymbologyCategory};
use nova_domain::report::{BarcodeLayout, BarcodeSpec, HrtPosition, SizeMode};
use serde::Serialize;

const PT_TO_MM: f64 = 25.4 / 72.0;
/// Fonte padrão do HRT (embutida no Typst).
pub const DEFAULT_HRT_FONT: &str = "DejaVu Sans Mono";
/// Passo máximo dos arcos do modo circular, em graus.
const ARC_STEP_DEG: f64 = 2.0;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "shape", rename_all = "camelCase")]
pub enum BarcodeShape {
    Rect { x: f64, y: f64, w: f64, h: f64 },
    Polygon { points: Vec<(f64, f64)> },
    /// `stroke` = 0 → disco cheio; > 0 → anel com essa espessura.
    Circle { cx: f64, cy: f64, d: f64, stroke: f64 },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarcodeText {
    pub x: f64,
    /// Linha de base.
    pub baseline: f64,
    pub size_pt: f64,
    /// `left`, `center` ou `right` em relação a `x`.
    pub halign: &'static str,
    pub text: String,
    pub font: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarcodeDrawing {
    pub inner_width: f64,
    pub inner_height: f64,
    pub shapes: Vec<BarcodeShape>,
    pub texts: Vec<BarcodeText>,
    pub warnings: Vec<String>,
}

/// Entrada da geometria além do plot e da especificação.
pub struct LayoutInput<'a> {
    pub plot: &'a BarcodePlot,
    pub spec: &'a BarcodeSpec,
    pub category: SymbologyCategory,
    /// Caixa do elemento, em mm (já rotacionada: é o que aparece na página).
    pub box_width: f64,
    pub box_height: f64,
    /// HRT alternativo já avaliado (`hrt.text`).
    pub hrt_text: Option<String>,
    /// X mínimo declarado pela extensão.
    pub min_xdim: Option<f64>,
}

pub fn layout(input: &LayoutInput) -> BarcodeDrawing {
    let (iw, ih) = if matches!(input.spec.rotation, 90 | 270) {
        (input.box_height, input.box_width)
    } else {
        (input.box_width, input.box_height)
    };
    let mut d = BarcodeDrawing { inner_width: iw, inner_height: ih, ..Default::default() };
    let p = input.plot;
    if !(p.width > 0.0 && p.height > 0.0) {
        d.warnings.push("o codificador devolveu um símbolo vazio".into());
        return d;
    }
    match (&input.spec.layout, input.category) {
        (BarcodeLayout::Circular { inner_radius, outer_radius, start_angle }, SymbologyCategory::Linear) => {
            circular(input, &mut d, *inner_radius, *outer_radius, *start_angle)
        }
        (BarcodeLayout::Circular { .. }, _) => {
            d.warnings.push("modo circular só se aplica a simbologias lineares; desenhado no modo normal".into());
            uniform(input, &mut d);
        }
        (_, SymbologyCategory::Linear) => linear(input, &mut d),
        _ => uniform(input, &mut d),
    }
    d
}

fn bars_extent(p: &BarcodePlot) -> (f64, f64, f64, f64) {
    let mut x0 = f64::INFINITY;
    let mut x1 = f64::NEG_INFINITY;
    let mut top = f64::INFINITY;
    for r in &p.rectangles {
        x0 = x0.min(r.x);
        x1 = x1.max(r.x + r.width);
        top = top.min(r.y);
    }
    // base "principal" das barras: a mais frequente (barras de guarda do EAN descem além dela)
    let mut bottoms: Vec<i64> = p.rectangles.iter().map(|r| ((r.y + r.height) * 1000.0).round() as i64).collect();
    bottoms.sort_unstable();
    let mut best = (0usize, 0i64);
    let mut i = 0;
    while i < bottoms.len() {
        let j = bottoms[i..].iter().take_while(|&&b| b == bottoms[i]).count();
        if j > best.0 {
            best = (j, bottoms[i]);
        }
        i += j;
    }
    (x0, x1, top, best.1 as f64 / 1000.0)
}

fn font(input: &LayoutInput) -> String {
    input.spec.hrt.font_family.clone().filter(|f| !f.trim().is_empty()).unwrap_or_else(|| DEFAULT_HRT_FONT.into())
}

fn halign(code: i64) -> &'static str {
    match code {
        1 => "left",
        2 => "right",
        _ => "center",
    }
}

/// 1D: largura pelo módulo (ou ajustada à caixa); as barras ocupam a altura da caixa menos o HRT.
fn linear(input: &LayoutInput, d: &mut BarcodeDrawing) {
    let (p, spec) = (input.plot, input.spec);
    if p.rectangles.is_empty() {
        d.warnings.push("o codificador não devolveu barras".into());
        return;
    }
    let (iw, ih) = (d.inner_width, d.inner_height);
    let sx = match spec.size.mode {
        SizeMode::Xdim => spec.size.xdim,
        SizeMode::Fit | SizeMode::Stretch => iw / p.width,
    };
    check_xdim(input, sx, d);
    let symbol_w = p.width * sx;
    if symbol_w > iw + 0.01 {
        d.warnings.push(format!(
            "o símbolo ({symbol_w:.1} mm com X = {sx:.3} mm) é mais largo que a caixa ({iw:.1} mm)"
        ));
    }
    let ox = (iw - symbol_w) / 2.0; // centralizado na caixa
    let (_, _, top, bottom) = bars_extent(p);

    // HRT: do motor (posição normativa) ou desenhado pela engine (texto alternativo/acima)
    let show = spec.hrt.show && (!p.strings.is_empty() || input.hrt_text.is_some());
    let engine_size_mm = p.strings.first().map(|s| s.fsize * sx).filter(|s| *s > 0.0).unwrap_or(9.0 * sx);
    let size_mm = spec.hrt.font_size.map(|pt| pt * PT_TO_MM).unwrap_or(engine_size_mm);
    let gap = sx; // 1 módulo entre barras e texto, como o Zint
    let text_band = if show { gap + size_mm * 1.15 } else { 0.0 };
    let bar_h = ih - text_band;
    if bar_h < 2.0 {
        d.warnings.push(format!("altura insuficiente: sobram {bar_h:.1} mm para as barras"));
    }
    let bar_h = bar_h.max(0.5);
    let sy = bar_h / (bottom - top).max(f64::EPSILON);
    let oy = if show && spec.hrt.position == HrtPosition::Above { text_band } else { 0.0 };

    for r in &p.rectangles {
        // barras de guarda (EAN/UPC) descem proporcionalmente ao módulo, não à altura
        let y0 = oy + (r.y - top) * sy;
        let extra = (r.y + r.height - bottom).max(0.0) * sx;
        let h = ((r.y + r.height).min(bottom) - r.y.max(top)).max(0.0) * sy + extra;
        d.shapes.push(BarcodeShape::Rect { x: ox + r.x * sx, y: y0, w: r.width * sx, h });
    }
    if !show {
        return;
    }
    let baseline =
        if spec.hrt.position == HrtPosition::Above { size_mm * 0.9 } else { bar_h + gap + size_mm * 0.9 };
    let size_pt = size_mm / PT_TO_MM;
    match &input.hrt_text {
        Some(t) => d.texts.push(BarcodeText {
            x: ox + symbol_w / 2.0,
            baseline,
            size_pt,
            halign: "center",
            text: t.clone(),
            font: font(input),
        }),
        None => {
            for s in &p.strings {
                d.texts.push(BarcodeText {
                    x: ox + s.x * sx,
                    baseline,
                    size_pt,
                    halign: halign(s.halign),
                    text: s.text.clone(),
                    font: font(input),
                })
            }
        }
    }
}

/// 2D, empilhados e compostos: escala uniforme (ou esticada), centralizado.
fn uniform(input: &LayoutInput, d: &mut BarcodeDrawing) {
    let (p, spec) = (input.plot, input.spec);
    let (iw, ih) = (d.inner_width, d.inner_height);
    let (sx, sy) = match spec.size.mode {
        SizeMode::Xdim => (spec.size.xdim, spec.size.xdim),
        SizeMode::Fit => {
            let s = (iw / p.width).min(ih / p.height);
            (s, s)
        }
        SizeMode::Stretch => (iw / p.width, ih / p.height),
    };
    check_xdim(input, sx.min(sy), d);
    let (w, h) = (p.width * sx, p.height * sy);
    if w > iw + 0.01 || h > ih + 0.01 {
        d.warnings.push(format!("o símbolo ({w:.1} × {h:.1} mm) não cabe na caixa ({iw:.1} × {ih:.1} mm)"));
    }
    let (ox, oy) = ((iw - w) / 2.0, (ih - h) / 2.0);
    for r in &p.rectangles {
        d.shapes.push(BarcodeShape::Rect { x: ox + r.x * sx, y: oy + r.y * sy, w: r.width * sx, h: r.height * sy });
    }
    for hx in &p.hexagons {
        // hexágono do Zint: `diameter` = diâmetro inscrito; rotação 0/180 = vértice no topo
        let (cx, cy) = (ox + hx.x * sx, oy + hx.y * sy);
        let radius = hx.diameter / 3f64.sqrt() * sx; // circunscrito
        let base = if (hx.rotation as i64) % 180 == 0 { -90.0 } else { 0.0 };
        let points = (0..6)
            .map(|k| {
                let a = (base + 60.0 * k as f64).to_radians();
                (cx + radius * a.cos(), cy + radius * a.sin())
            })
            .collect();
        d.shapes.push(BarcodeShape::Polygon { points });
    }
    for c in &p.circles {
        d.shapes.push(BarcodeShape::Circle { cx: ox + c.x * sx, cy: oy + c.y * sy, d: c.diameter * sx, stroke: c.width * sx });
    }
    for s in &p.strings {
        d.texts.push(BarcodeText {
            x: ox + s.x * sx,
            baseline: oy + s.y * sy,
            size_pt: s.fsize * sy / PT_TO_MM,
            halign: halign(s.halign),
            text: s.text.clone(),
            font: font(input),
        });
    }
}

/// Variante circular (D-04, experimental): cada módulo vira um setor de anel. A zona de
/// silêncio do plot vira o vão angular entre o fim e o início do símbolo.
fn circular(input: &LayoutInput, d: &mut BarcodeDrawing, r_in: f64, r_out: f64, start_deg: f64) {
    let p = input.plot;
    let (iw, ih) = (d.inner_width, d.inner_height);
    if p.rectangles.is_empty() || !(r_in > 0.0 && r_out > r_in) {
        d.warnings.push("modo circular: raios inválidos ou símbolo vazio".into());
        return;
    }
    if 2.0 * r_out > iw.min(ih) + 0.01 {
        d.warnings.push(format!("modo circular: diâmetro externo ({:.1} mm) maior que a caixa", 2.0 * r_out));
    }
    let total = p.width; // inclui as zonas de silêncio
    let per_unit = std::f64::consts::TAU / total;
    let module_arc = r_in * per_unit;
    let min = input.min_xdim.unwrap_or(0.0);
    if module_arc < min {
        let r_min = min / per_unit;
        d.warnings.push(format!(
            "modo circular: módulo de {module_arc:.3} mm no raio interno, abaixo do mínimo {min} mm; use raio interno ≥ {r_min:.1} mm"
        ));
    }
    let (cx, cy) = (iw / 2.0, ih / 2.0);
    let a0 = (start_deg - 90.0).to_radians();
    let at = |r: f64, a: f64| (cx + r * a.cos(), cy + r * a.sin());
    for r in &p.rectangles {
        let (s, e) = (a0 + r.x * per_unit, a0 + (r.x + r.width) * per_unit);
        let steps = (((e - s).to_degrees() / ARC_STEP_DEG).ceil() as usize).max(1);
        let mut points: Vec<(f64, f64)> = (0..=steps).map(|k| at(r_in, s + (e - s) * k as f64 / steps as f64)).collect();
        points.extend((0..=steps).rev().map(|k| at(r_out, s + (e - s) * k as f64 / steps as f64)));
        d.shapes.push(BarcodeShape::Polygon { points });
    }
    if input.spec.hrt.show {
        let text = input.hrt_text.clone().or_else(|| p.strings.first().map(|s| s.text.clone()));
        if let Some(text) = text {
            let size_pt = input.spec.hrt.font_size.unwrap_or_else(|| (r_in * 0.35 / PT_TO_MM).clamp(4.0, 12.0));
            d.texts.push(BarcodeText {
                x: cx,
                baseline: cy + size_pt * PT_TO_MM * 0.35,
                size_pt,
                halign: "center",
                text,
                font: font(input),
            });
        }
    }
}

fn check_xdim(input: &LayoutInput, x: f64, d: &mut BarcodeDrawing) {
    if let Some(min) = input.min_xdim {
        if x + 1e-9 < min {
            d.warnings.push(format!("módulo de {x:.3} mm abaixo do mínimo da simbologia ({min} mm)"));
        }
    }
}

#[cfg(test)]
mod tests {
    use nova_domain::barcode::{PlotRect, PlotString};
    use nova_domain::report::{BarcodeSpec, SizeMode};

    use super::*;

    fn rect(x: f64, w: f64) -> PlotRect {
        PlotRect { x, y: 0.0, width: w, height: 50.0, ink: None }
    }

    /// 3 barras em 20 módulos (zona de silêncio de 5 de cada lado) + HRT.
    fn plot() -> BarcodePlot {
        BarcodePlot {
            width: 20.0,
            height: 60.0,
            rectangles: vec![rect(5.0, 1.0), rect(7.0, 2.0), rect(14.0, 1.0)],
            strings: vec![PlotString { x: 10.0, y: 59.0, fsize: 7.0, text: "ABC".into(), ..Default::default() }],
            ..Default::default()
        }
    }

    fn input<'a>(p: &'a BarcodePlot, spec: &'a BarcodeSpec, w: f64, h: f64) -> LayoutInput<'a> {
        LayoutInput {
            plot: p,
            spec,
            category: SymbologyCategory::Linear,
            box_width: w,
            box_height: h,
            hrt_text: None,
            min_xdim: None,
        }
    }

    #[test]
    fn linear_xdim_is_exact_and_bars_fill_height_minus_hrt() {
        let (p, spec) = (plot(), BarcodeSpec::code128("ABC"));
        let d = layout(&input(&p, &spec, 10.0, 15.0));
        assert!(d.warnings.is_empty(), "{:?}", d.warnings);
        let BarcodeShape::Rect { x, w, h, .. } = d.shapes[0] else { panic!() };
        // símbolo 20 × 0,33 = 6,6 mm, centralizado numa caixa de 10 mm
        assert!((x - (1.7 + 5.0 * 0.33)).abs() < 1e-9, "{x}");
        assert!((w - 0.33).abs() < 1e-9);
        let text_band = 0.33 + 7.0 * 0.33 * 1.15;
        assert!((h - (15.0 - text_band)).abs() < 1e-9, "{h}");
        assert_eq!(d.texts.len(), 1);
        assert_eq!(d.texts[0].halign, "center");
    }

    #[test]
    fn hidden_hrt_and_too_narrow_box() {
        let p = plot();
        let mut spec = BarcodeSpec::code128("ABC");
        spec.hrt.show = false;
        let d = layout(&input(&p, &spec, 5.0, 10.0));
        assert!(d.texts.is_empty());
        let BarcodeShape::Rect { h, .. } = d.shapes[0] else { panic!() };
        assert_eq!(h, 10.0);
        assert!(d.warnings[0].contains("mais largo que a caixa"), "{:?}", d.warnings);
    }

    #[test]
    fn rotation_swaps_the_inner_frame() {
        let p = plot();
        let mut spec = BarcodeSpec::code128("ABC");
        spec.rotation = 90;
        let d = layout(&input(&p, &spec, 15.0, 10.0));
        assert_eq!((d.inner_width, d.inner_height), (10.0, 15.0));
    }

    #[test]
    fn matrix_fit_is_uniform_and_centered() {
        let p = BarcodePlot {
            width: 10.0,
            height: 10.0,
            rectangles: vec![PlotRect { x: 0.0, y: 0.0, width: 1.0, height: 1.0, ink: None }],
            ..Default::default()
        };
        let mut spec = BarcodeSpec::code128("x");
        spec.size.mode = SizeMode::Fit;
        let mut i = input(&p, &spec, 30.0, 20.0);
        i.category = SymbologyCategory::Matrix;
        let d = layout(&i);
        assert_eq!(d.shapes[0], BarcodeShape::Rect { x: 5.0, y: 0.0, w: 2.0, h: 2.0 });
    }

    #[test]
    fn circular_maps_modules_to_ring_sectors() {
        let p = plot();
        let mut spec = BarcodeSpec::code128("ABC");
        spec.layout = BarcodeLayout::Circular { inner_radius: 5.0, outer_radius: 9.0, start_angle: 0.0 };
        let mut i = input(&p, &spec, 20.0, 20.0);
        i.min_xdim = Some(2.0);
        let d = layout(&i);
        assert_eq!(d.shapes.len(), 3);
        let BarcodeShape::Polygon { points } = &d.shapes[0] else { panic!() };
        // primeiro ponto: raio interno, ângulo de 5 módulos de 20 a partir do topo (90°) → à direita
        let (x, y) = points[0];
        assert!((x - 15.0).abs() < 1e-9 && (y - 10.0).abs() < 1e-9, "{x},{y}");
        // módulo no raio interno = 5 × 2π/20 ≈ 1,57 mm < 2 mm → aviso com o raio sugerido
        assert!(d.warnings.iter().any(|w| w.contains("raio interno ≥ 6.4")), "{:?}", d.warnings);
        assert_eq!(d.texts[0].text, "ABC");
    }

    #[test]
    fn circular_on_matrix_falls_back_with_warning() {
        let p = plot();
        let mut spec = BarcodeSpec::code128("ABC");
        spec.layout = BarcodeLayout::Circular { inner_radius: 5.0, outer_radius: 9.0, start_angle: 0.0 };
        let mut i = input(&p, &spec, 20.0, 20.0);
        i.category = SymbologyCategory::Matrix;
        let d = layout(&i);
        assert!(d.warnings[0].contains("só se aplica"));
        assert!(matches!(d.shapes[0], BarcodeShape::Rect { .. }));
    }
}
