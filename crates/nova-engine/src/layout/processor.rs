use std::collections::HashMap;
use std::rc::Rc;
use std::path::Path;
use std::sync::Arc;

use nova_domain::barcode::{BarcodePlot, EncodeError, EncodeErrorCode, EncodeRequest, SymbologyCategory, SymbologyDescriptor};
use nova_domain::ports::BarcodeEncoder;

use nova_domain::report::{
    Align, Band, BandType, BarcodeSpec, ElementKind, ImageFit, ImageKind, LineDirection, MatrixSpec, ReportDefinition,
    ReportElement, TableSpec, VerticalAlign, image_ref,
};
use polars::prelude::DataFrame;

use super::assets::{AssetResolver, field_image_source};
use crate::data::DataContext;
use crate::expression::{FormulaEngine, PAGE_NUMBER_MARK, TOTAL_PAGES_MARK};
use crate::render::{PageConfig, RenderedBand, RenderedElement, RenderedReport, TableCell};
use crate::EngineResult;

const PT_TO_MM: f64 = 25.4 / 72.0;

/// Segmento contínuo de linhas com a mesma chave de grupo.
#[derive(Debug, Clone, Copy)]
struct Segment {
    start: usize,
    len: usize,
}

pub struct ReportProcessor<'a> {
    def: &'a ReportDefinition,
    data: &'a DataContext,
    engine: FormulaEngine,
    assets: AssetResolver,
    warnings: Vec<String>,
    main: Option<DataFrame>,
    barcodes: Option<Arc<dyn BarcodeEncoder>>,
    symbologies: HashMap<(String, String), SymbologyDescriptor>,
    /// Cache por (extensão, simbologia, dados, opções) dentro do render (RNF-BC-PRF-03).
    barcode_cache: HashMap<String, Result<BarcodePlot, EncodeError>>,
    /// Cada gráfico usa toda a sua consulta, inclusive em bandas repetidas.
    chart_assets: HashMap<String, Option<String>>,
    /// Variações distintas (chaves de `Parent`) já desenhadas por gráfico, limitadas a
    /// [`MAX_CHART_VARIANTS`].
    chart_variants: HashMap<String, usize>,
    /// Índice do caminho rápido `Fields.x == Parent.y` por gráfico (`None`: filtro sem índice).
    chart_index: HashMap<String, Option<Rc<ChartIndex>>>,
    /// Ordem global de cores por gráfico filtrado.
    chart_palettes: HashMap<String, Option<Rc<Vec<Vec<Option<String>>>>>>,
    /// Avisos de gráfico já emitidos por (elemento, código): posição em `warnings`, contagem e texto.
    chart_warnings: HashMap<(String, &'static str), (usize, usize, String)>,
    /// Banda em processamento (avisos de `Parent` fora da Detail).
    band_type: Option<BandType>,
    /// Preview mostra o quadro de erro no lugar do gráfico; a exportação deixa o espaço vazio
    /// (a mensagem pode citar campos e consultas internos) e mantém só o aviso.
    preview: bool,
}

/// Teto de imagens distintas de um mesmo gráfico vinculado por `Parent` (ex.: um por cliente na
/// Detail). Acima dele as linhas seguintes ficam sem gráfico, com um aviso: protege preview e
/// memória quando a chave é única por linha. ~2–5 KB de SVG por imagem → até ~2,5 MB.
pub const MAX_CHART_VARIANTS: usize = 500;

/// Dataset do gráfico indexado pelos campos de `Fields.x == Parent.y`.
struct ChartIndex {
    df: DataFrame,
    rows: HashMap<Vec<String>, Vec<polars::prelude::IdxSize>>,
}

impl<'a> ReportProcessor<'a> {
    pub fn new(def: &'a ReportDefinition, data: &'a DataContext, base_dir: Option<&Path>) -> Self {
        // idioma de formatação do relatório para esta thread (números, moedas, datas)
        crate::expression::format::set_locale(
            def.meta.locale.as_deref().and_then(crate::expression::format::Locale::parse).unwrap_or_default(),
        );
        let mut engine = FormulaEngine::new(&data.parameters, &def.meta.title);
        engine.set_param_labels(&data.param_labels);
        engine.set_report_info("Author", def.meta.author.clone().unwrap_or_default());
        engine.set_report_info("Description", def.meta.description.clone().unwrap_or_default());
        if let Some(p) = &def.source_path {
            engine.set_report_info("FileName", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            engine.set_report_info("FilePath", p.to_string_lossy());
        }
        let main = def.main_query_name().and_then(|q| data.datasets.get(&q).cloned());
        Self {
            def,
            data,
            engine,
            assets: AssetResolver::new(base_dir),
            warnings: vec![],
            main,
            barcodes: None,
            symbologies: HashMap::new(),
            barcode_cache: HashMap::new(),
            chart_assets: HashMap::new(),
            chart_variants: HashMap::new(),
            chart_index: HashMap::new(),
            chart_palettes: HashMap::new(),
            chart_warnings: HashMap::new(),
            band_type: None,
            preview: false,
        }
    }

    /// Render de preview: erros de dados do gráfico aparecem como quadro no lugar do gráfico.
    pub fn with_preview(mut self, preview: bool) -> Self {
        self.preview = preview;
        self
    }

    /// Codificador de barcodes (extensões). Sem ele, barcodes viram placeholder com aviso.
    pub fn with_barcodes(mut self, encoder: Arc<dyn BarcodeEncoder>) -> Self {
        self.symbologies =
            encoder.symbologies().into_iter().map(|s| ((s.extension.clone(), s.id.clone()), s)).collect();
        self.barcodes = Some(encoder);
        self
    }

    /// Chamadas reais ao codificador neste render (para testes de cache e medições).
    pub fn barcode_cache_len(&self) -> usize {
        self.barcode_cache.len()
    }

    pub fn process(mut self) -> EngineResult<RenderedReport> {
        let geo = self.def.page_geometry();
        self.engine.set_dataset(self.main.clone());
        let height = self.engine.dataset_height();
        let first = (height > 0).then_some(0);
        let last = height.checked_sub(1);

        let mut flow = Vec::new();

        // Page header/footer: contexto do relatório inteiro, primeira linha.
        self.engine.set_full_range();
        self.engine.set_row(first);
        let page_header = self.band_of(BandType::PageHeader).and_then(|b| self.render_band(b));
        let page_footer = self.band_of(BandType::PageFooter).and_then(|b| self.render_band(b));

        if let Some(b) = self.band_of(BandType::ReportHeader) {
            flow.extend(self.render_band(b));
        }

        if let Some(detail) = self.band_of(BandType::Detail) {
            self.process_detail(detail, height, &mut flow)?;
        }

        self.engine.set_full_range();
        self.engine.set_row(last);
        if let Some(b) = self.band_of(BandType::ReportFooter) {
            flow.extend(self.render_band(b));
        }

        Ok(RenderedReport {
            title: self.def.meta.title.clone(),
            page: PageConfig {
                width_mm: geo.width_mm,
                height_mm: geo.height_mm,
                margin_top_mm: geo.margins.top,
                margin_bottom_mm: geo.margins.bottom,
                margin_left_mm: geo.margins.left,
                margin_right_mm: geo.margins.right,
            },
            page_header,
            page_footer,
            flow_bands: flow,
            assets: std::mem::take(&mut self.assets.files),
            warnings: self.warnings,
        })
    }

    fn band_of(&self, t: BandType) -> Option<&'a Band> {
        self.def.band(t)
    }

    fn group_band(&self, t: BandType, group: &str) -> Option<&'a Band> {
        self.def.bands.iter().find(|b| b.band_type == t && b.group.as_deref() == Some(group))
    }

    fn process_detail(&mut self, detail: &'a Band, height: usize, flow: &mut Vec<RenderedBand>) -> EngineResult<()> {
        let groups = &self.def.groups;
        // Passo 1: chaves de grupo por linha → segmentos por nível.
        let mut segments: Vec<Vec<Segment>> = vec![Vec::new(); groups.len()];
        if !groups.is_empty() {
            let mut prev: Vec<Option<String>> = vec![None; groups.len()];
            for row in 0..height {
                self.engine.set_row(Some(row));
                let mut broke = false;
                for (lvl, g) in groups.iter().enumerate() {
                    let key = self.engine.eval_key(&g.expression)?;
                    if broke || prev[lvl].as_ref() != Some(&key) {
                        broke = true;
                        segments[lvl].push(Segment { start: row, len: 0 });
                        prev[lvl] = Some(key);
                    }
                    segments[lvl].last_mut().expect("segmento aberto").len += 1;
                }
            }
        }

        // Passo 2: emissão das bandas.
        let mut cursor = vec![0usize; groups.len()];
        for row in 0..height {
            for (lvl, g) in groups.iter().enumerate() {
                let seg = segments[lvl][cursor[lvl]];
                if seg.start == row {
                    self.engine.set_range(seg.start, seg.len);
                    self.engine.set_row(Some(row));
                    if let Some(b) = self.group_band(BandType::GroupHeader, &g.name) {
                        if let Some(mut rb) = self.render_band(b) {
                            rb.page_break_before = g.page_break_between && row > 0;
                            flow.push(rb);
                        }
                    } else if g.page_break_between && row > 0 {
                        if let Some(last) = flow.last_mut() {
                            last.page_break_after = true;
                        }
                    }
                }
            }

            match groups.len() {
                0 => self.engine.set_full_range(),
                n => {
                    let seg = segments[n - 1][cursor[n - 1]];
                    self.engine.set_range(seg.start, seg.len);
                }
            }
            self.engine.set_row(Some(row));
            flow.extend(self.render_band(detail));

            for (lvl, g) in groups.iter().enumerate().rev() {
                let seg = segments[lvl][cursor[lvl]];
                if seg.start + seg.len - 1 == row {
                    self.engine.set_range(seg.start, seg.len);
                    self.engine.set_row(Some(row));
                    if let Some(b) = self.group_band(BandType::GroupFooter, &g.name) {
                        flow.extend(self.render_band(b));
                    }
                    cursor[lvl] += 1;
                }
            }
        }
        Ok(())
    }

    /// Avalia uma banda no contexto corrente. Retorna `None` se invisível.
    fn render_band(&mut self, band: &Band) -> Option<RenderedBand> {
        self.band_type = Some(band.band_type);
        if let Some(v) = &band.visible {
            match self.engine.eval_bool(v) {
                Ok(false) => return None,
                Ok(true) => {}
                Err(e) => self.warn(&band.id, e),
            }
        }
        let mut height = band.height;
        let mut elements = Vec::with_capacity(band.elements.len());
        for el in &band.elements {
            if let Some(v) = &el.visible {
                match self.engine.eval_bool(v) {
                    Ok(false) => continue,
                    Ok(true) => {}
                    Err(e) => {
                        self.warn(&el.id, e);
                        continue;
                    }
                }
            }
            if let Some((rendered, needed_bottom)) = self.render_element(el) {
                height = height.max(needed_bottom);
                elements.push(rendered);
            }
        }
        Some(RenderedBand {
            source_band_id: band.id.clone(),
            band_type: serde_json::to_value(band.band_type).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
            height_mm: height,
            keep_together: band.keep_together,
            page_break_before: false,
            page_break_after: band.page_break_after,
            elements,
        })
    }

    /// Origem concreta de uma imagem: `image:<nome>` é resolvido em `images` (o tipo `database` lê o
    /// campo no registro corrente); os demais valores passam direto.
    fn image_source(&mut self, source: &str) -> Result<String, String> {
        let Some(name) = image_ref(source) else { return Ok(source.to_string()) };
        let img = self.def.find_image(name).ok_or_else(|| format!("imagem '{name}' não existe"))?;
        match img.kind {
            ImageKind::File | ImageKind::Embedded => Ok(img.value.clone()),
            ImageKind::Url => Err(format!("a imagem '{name}' (URL) não foi baixada antes da geração")),
            ImageKind::Database => {
                let field = img.field.as_deref().unwrap_or("").replace('"', "");
                let value = self.engine.eval_string(&format!("Fields[\"{field}\"]")).map_err(|e| e.to_string())?;
                field_image_source(&value)
            }
        }
    }

    /// Codifica e geometriza um barcode. Qualquer falha vira placeholder + aviso com a linha.
    fn render_barcode(&mut self, el: &ReportElement, spec: &BarcodeSpec) -> RenderedElement {
        use nova_domain::report::ValueKind;
        let placeholder = |message: String, missing: bool| RenderedElement::Placeholder {
            x_mm: el.x,
            y_mm: el.y,
            width_mm: el.width,
            height_mm: el.height,
            message,
            missing,
        };
        let row = self.engine.position().1.map(|r| format!("linha {}: ", r + 1)).unwrap_or_default();
        let sym = &spec.symbology;

        let value = match spec.value_kind {
            ValueKind::Text => spec.value.clone(),
            ValueKind::Expression => match self.engine.eval_string(&spec.value) {
                Ok(v) => v,
                Err(e) => {
                    self.warn(&el.id, format!("{row}código de barras: {e}"));
                    return placeholder(format!("Expressão inválida: {e}"), false);
                }
            },
        };
        let hrt_text = match &spec.hrt.text {
            Some(expr) if spec.hrt.show => match self.engine.eval_string(expr) {
                Ok(t) => Some(t),
                Err(e) => {
                    self.warn(&el.id, format!("{row}texto legível: {e}"));
                    None
                }
            },
            _ => None,
        };
        if value.is_empty() {
            self.warn(&el.id, format!("{row}código de barras sem dados"));
            return placeholder(format!("Sem dados · {}", sym.id), false);
        }
        let Some(encoder) = self.barcodes.clone() else {
            self.warn(&el.id, format!("extensão `{}` indisponível neste ambiente", sym.extension));
            return placeholder(format!("Extensão `{}` não encontrada: {}", sym.extension, sym.id), true);
        };
        let descriptor = self.symbologies.get(&(sym.extension.clone(), sym.id.clone())).cloned();

        let mut options = spec.options.clone();
        let engine_hrt = spec.hrt.show
            && hrt_text.is_none()
            && spec.hrt.position == nova_domain::report::HrtPosition::Below
            && !matches!(spec.layout, nova_domain::report::BarcodeLayout::Circular { .. });
        if descriptor.as_ref().is_some_and(|d| d.supports_hrt) && !options.contains_key("show-hrt") {
            // circular e texto alternativo: a engine desenha o texto; o motor só informa o conteúdo
            options.insert("show-hrt".into(), spec.hrt.show.into());
        }
        let request = EncodeRequest { extension: sym.extension.clone(), symbology: sym.id.clone(), data: value.into_bytes(), options };
        let key = serde_json::to_string(&request).unwrap_or_default();
        let result = match self.barcode_cache.get(&key) {
            Some(r) => r.clone(),
            None => {
                let r = encoder.encode(&request);
                self.barcode_cache.insert(key, r.clone());
                r
            }
        };
        let plot = match result {
            Ok(p) => p,
            Err(e) => {
                let missing = e.code == EncodeErrorCode::ExtensionUnavailable;
                let shown = String::from_utf8_lossy(&request.data).chars().take(40).collect::<String>();
                self.warn(&el.id, format!("{row}{} \"{shown}\": {}", sym.id, e));
                return placeholder(format!("{} · {}", sym.id, e.message), missing);
            }
        };
        if let Some(w) = &plot.warning {
            self.warn(&el.id, format!("{row}{}: {w}", sym.id));
        }
        let drawing = crate::layout::barcode::layout(&crate::layout::barcode::LayoutInput {
            plot: &plot,
            spec,
            category: descriptor.as_ref().map(|d| d.category).unwrap_or(SymbologyCategory::Matrix),
            box_width: el.width,
            box_height: el.height,
            hrt_text: if engine_hrt { None } else { hrt_text.or_else(|| plot.strings.first().map(|s| s.text.clone())) },
            min_xdim: descriptor.as_ref().and_then(|d| d.min_xdim),
        });
        for w in &drawing.warnings {
            self.warn(&el.id, format!("{}: {w}", sym.id));
        }
        RenderedElement::Barcode {
            x_mm: el.x,
            y_mm: el.y,
            width_mm: el.width,
            height_mm: el.height,
            rotation: spec.rotation,
            inner_width_mm: drawing.inner_width,
            inner_height_mm: drawing.inner_height,
            foreground_hex: spec.foreground.clone(),
            background_hex: spec.background.clone(),
            shapes: drawing.shapes,
            texts: drawing.texts,
        }
    }

    /// Aviso de gráfico deduplicado por (elemento, código): repetições por linha ou por valor de
    /// `Parent` viram uma contagem no primeiro aviso.
    fn chart_warn(&mut self, id: &str, code: &'static str, message: &str) {
        if let Some((index, count, first)) = self.chart_warnings.get_mut(&(id.to_string(), code)) {
            *count += 1;
            let text = format!("{id}: {first} {}", super::chart::occurrences(*count));
            if let Some(slot) = self.warnings.get_mut(*index) {
                *slot = text;
            }
            return;
        }
        if self.warnings.len() < 200 {
            self.chart_warnings.insert((id.to_string(), code), (self.warnings.len(), 1, message.to_string()));
            self.warnings.push(format!("{id}: {message}"));
        }
    }

    fn warn(&mut self, id: &str, e: impl std::fmt::Display) {
        let msg = format!("{id}: {e}");
        if !self.warnings.contains(&msg) && self.warnings.len() < 200 {
            self.warnings.push(msg);
        }
    }

    /// Retorna o elemento renderizado e a coordenada inferior necessária (para can-grow).
    fn render_element(&mut self, el: &ReportElement) -> Option<(RenderedElement, f64)> {
        let s = &el.style;
        let bottom = el.y + el.height;
        let eval_color = |engine: &mut FormulaEngine, expr: &Option<String>| {
            expr.as_ref().and_then(|e| engine.eval_string(e).ok()).filter(|c| !c.is_empty())
        };
        match &el.kind {
            ElementKind::Label { .. } | ElementKind::Expression { .. } => {
                let text = match &el.kind {
                    ElementKind::Label { text } => {
                        text.replace("{PAGE}", PAGE_NUMBER_MARK).replace("{PAGES}", TOTAL_PAGES_MARK)
                    }
                    ElementKind::Expression { expression, format } => {
                        match self.engine.eval_formatted(expression, format.as_deref()) {
                            Ok(t) => t,
                            Err(e) => {
                                self.warn(&el.id, e);
                                "#ERRO".into()
                            }
                        }
                    }
                    _ => unreachable!(),
                };
                let color = eval_color(&mut self.engine, &el.color_expression).unwrap_or_else(|| s.color.clone());
                let bg = eval_color(&mut self.engine, &el.background_expression).or_else(|| s.background.clone());
                let mut h = el.height;
                if el.can_grow {
                    h = h.max(estimate_text_height(&text, el.width - 2.0 * s.padding, s.font_size) + 2.0 * s.padding);
                }
                Some((
                    RenderedElement::TextBox {
                        x_mm: el.x,
                        y_mm: el.y,
                        width_mm: el.width,
                        height_mm: h,
                        text,
                        font_family: s.font_family.clone(),
                        font_size_pt: s.font_size,
                        bold: s.bold,
                        italic: s.italic,
                        underline: s.underline,
                        color_hex: color,
                        bg_color_hex: bg,
                        border_pt: s.border_width,
                        border_color_hex: s.border_color.clone(),
                        padding_mm: s.padding,
                        align: align_str(s.align).into(),
                        valign: match s.vertical_align {
                            VerticalAlign::Top => "top",
                            VerticalAlign::Middle => "middle",
                            VerticalAlign::Bottom => "bottom",
                        }
                        .into(),
                        can_grow: el.can_grow,
                    },
                    el.y + h,
                ))
            }
            ElementKind::Image { source, fit } => match self.image_source(source).and_then(|s| self.assets.resolve(&s)) {
                Ok(vpath) => Some((
                    RenderedElement::Image {
                        x_mm: el.x,
                        y_mm: el.y,
                        width_mm: el.width,
                        height_mm: el.height,
                        virtual_path: vpath,
                        fit: match fit {
                            ImageFit::Contain => "contain",
                            ImageFit::Cover => "cover",
                            ImageFit::Stretch => "stretch",
                        }
                        .into(),
                    },
                    bottom,
                )),
                Err(e) => {
                    self.warn(&el.id, format!("imagem: {e}"));
                    None
                }
            },
            ElementKind::Line { direction } => {
                let (x2, y2) = match direction {
                    LineDirection::Horizontal => (el.x + el.width, el.y),
                    LineDirection::Vertical => (el.x, el.y + el.height),
                    LineDirection::Diagonal => (el.x + el.width, el.y + el.height),
                };
                Some((
                    RenderedElement::Line {
                        x1_mm: el.x,
                        y1_mm: el.y,
                        x2_mm: x2,
                        y2_mm: y2,
                        stroke_pt: if s.border_width > 0.0 { s.border_width } else { 0.5 },
                        color_hex: s.border_color.clone(),
                    },
                    bottom,
                ))
            }
            ElementKind::Rectangle { radius } => {
                let fill = eval_color(&mut self.engine, &el.background_expression).or_else(|| s.background.clone());
                Some((
                    RenderedElement::Rect {
                        x_mm: el.x,
                        y_mm: el.y,
                        width_mm: el.width,
                        height_mm: el.height,
                        stroke_pt: s.border_width,
                        stroke_color_hex: s.border_color.clone(),
                        fill_hex: fill,
                        radius_mm: *radius,
                    },
                    bottom,
                ))
            }
            ElementKind::Barcode(spec) => Some((self.render_barcode(el, spec), bottom)),
            ElementKind::Chart(spec) => {
                // Com `Parent.<campo>` no filtro, o gráfico depende da linha da banda: a chave do
                // cache inclui os valores desses campos (linhas com o mesmo valor reaproveitam a
                // imagem). Os demais nomes do filtro (Fields, Group, Report, Params, agregações)
                // são avaliados sobre o dataset do gráfico e não variam entre linhas da banda.
                let parent = super::chart::parent_fields(&spec.row_filter);
                let key = match &parent {
                    None => el.id.clone(),
                    Some(fields) if fields.is_empty() => format!("{}\u{1}{}", el.id, self.engine.fields_key()),
                    Some(fields) => {
                        let values: Vec<String> = fields.iter().map(|f| self.engine.field_key(f)).collect();
                        format!("{}\u{1}{}", el.id, values.join("\u{1}"))
                    }
                };
                let virtual_path = if let Some(cached) = self.chart_assets.get(&key) {
                    cached.clone()
                } else {
                    if parent.is_some() {
                        let variants = self.chart_variants.entry(el.id.clone()).or_default();
                        if *variants >= MAX_CHART_VARIANTS {
                            let message = super::chart::notice("chartTooManyVariants", &MAX_CHART_VARIANTS.to_string());
                            self.chart_warn(&el.id, "chartTooManyVariants", &message);
                            return None;
                        }
                        *variants += 1;
                        self.check_parent(&el.id, parent.as_deref().unwrap_or_default());
                    }
                    let svg = if spec.is_incomplete() {
                        Some(super::chart::placeholder(spec, el.width, el.height))
                    } else {
                        let palette = self.chart_palette(&el.id, spec);
                        match self.chart_dataset(&el.id, spec).and_then(|df| {
                            super::chart::draw_full(spec, &df, el.width, el.height, palette.as_deref().map(Vec::as_slice))
                                .map_err(|e| (e.code(), e.to_string()))
                        }) {
                            Ok((svg, notes)) => {
                                for note in notes {
                                    self.chart_warn(&el.id, note.code(), &note.to_string());
                                }
                                Some(svg)
                            }
                            Err((code, message)) => {
                                self.chart_warn(&el.id, code, &message);
                                self.preview.then(|| super::chart::error_box(spec, el.width, el.height, &message))
                            }
                        }
                    };
                    let path = svg.and_then(|svg| self.assets.resolve(&format!("data:image/svg+xml,{svg}"))
                        .map_err(|e| self.warn(&el.id, e)).ok());
                    self.chart_assets.insert(key, path.clone());
                    path
                }?;
                Some((RenderedElement::Image {
                    x_mm: el.x, y_mm: el.y, width_mm: el.width, height_mm: el.height,
                    virtual_path, fit: "contain".into(),
                }, bottom))
            }
            ElementKind::Table(spec) => self.render_table(el, spec).map(|t| (t, bottom)),
            ElementKind::Matrix(spec) => self.render_matrix(el, spec).map(|t| (t, bottom)),
        }
    }

    /// Ordem global de cores do gráfico filtrado (mesma cor por série/categoria em todas as
    /// variações da banda), calculada uma vez por elemento sobre o dataset completo.
    fn chart_palette(&mut self, id: &str, spec: &nova_domain::report::ChartSpec) -> Option<Rc<Vec<Vec<Option<String>>>>> {
        if spec.row_filter.trim().is_empty() {
            return None;
        }
        if let Some(cached) = self.chart_palettes.get(id) {
            return cached.clone();
        }
        let palette = self.data.datasets.get(&spec.data_source).and_then(|df| super::chart::palette_keys(spec, df)).map(Rc::new);
        self.chart_palettes.insert(id.to_string(), palette.clone());
        palette
    }

    /// Avisos de `Parent` sem linha de banda, fora da Detail ou com campo inexistente.
    fn check_parent(&mut self, id: &str, fields: &[String]) {
        if !self.engine.has_fields() {
            let message = super::chart::notice("chartParentNoRow", "");
            self.chart_warn(id, "chartParentNoRow", &message);
            return;
        }
        match self.band_type {
            Some(BandType::Detail | BandType::GroupHeader | BandType::GroupFooter) | None => {}
            Some(other) => {
                let row = super::chart::which_row(other == BandType::ReportFooter);
                let message = super::chart::notice("chartParentOutsideDetail", row);
                self.chart_warn(id, "chartParentOutsideDetail", &message);
            }
        }
        for field in fields {
            if !self.engine.has_field(field) {
                let message = super::chart::notice("chartParentField", field);
                self.chart_warn(id, "chartParentField", &message);
            }
        }
    }

    fn chart_dataset(&mut self, id: &str, spec: &nova_domain::report::ChartSpec) -> Result<DataFrame, (&'static str, String)> {
        let df = self.data.dataset(&spec.data_source).map_err(|e| ("chartDataset", e.to_string()))?.clone();
        if spec.row_filter.trim().is_empty() { return Ok(df); }
        // Caminho rápido: `Fields.x == Parent.y [&& resto]` usa o índice do dataset por `x`.
        if let Some(plan) = super::chart::plan_filter(&spec.row_filter) {
            let parent_key: Option<Vec<String>> = plan.keys.iter().map(|(_, p)| self.engine.equality_key(p)).collect();
            if let (Some(index), Some(parent_key)) = (self.chart_index(id, &df, &plan), parent_key) {
                let rows = index.rows.get(&parent_key).cloned().unwrap_or_default();
                return self.filter_rows(&index.df, Some(rows), &plan.rest);
            }
        }
        self.filter_rows(&df, None, &spec.row_filter)
    }

    /// Índice do dataset do gráfico pelos campos `x` do plano, construído uma vez por elemento.
    /// `None` se algum campo não existir ou tiver valor sem chave estável (avaliação linha a linha).
    fn chart_index(&mut self, id: &str, df: &DataFrame, plan: &super::chart::FilterPlan) -> Option<Rc<ChartIndex>> {
        if let Some(cached) = self.chart_index.get(id) {
            return cached.clone();
        }
        let index = (|| {
            if plan.keys.iter().any(|(f, _)| df.column(f).is_err()) {
                return None;
            }
            let ((start, len), current) = self.engine.position();
            self.engine.set_dataset(Some(df.clone()));
            let mut rows: HashMap<Vec<String>, Vec<polars::prelude::IdxSize>> = HashMap::new();
            let mut ok = true;
            for row in 0..df.height() {
                self.engine.set_row(Some(row));
                match plan.keys.iter().map(|(f, _)| self.engine.equality_key(f)).collect::<Option<Vec<_>>>() {
                    Some(key) => rows.entry(key).or_default().push(row as polars::prelude::IdxSize),
                    None => { ok = false; break; }
                }
            }
            self.engine.set_dataset(self.main.clone());
            self.engine.set_range(start, len);
            self.engine.set_row(current);
            ok.then(|| Rc::new(ChartIndex { df: df.clone(), rows }))
        })();
        self.chart_index.insert(id.to_string(), index.clone());
        index
    }

    /// Aplica `filter` às linhas `rows` (todas, se `None`) do dataset do gráfico. O contexto é o
    /// dataset inteiro (Group, agregações e RECORD_NUMBER iguais com ou sem índice), com `Parent`
    /// = linha corrente da banda; ao final o contexto do relatório é restaurado.
    fn filter_rows(&mut self, df: &DataFrame, rows: Option<Vec<polars::prelude::IdxSize>>, filter: &str) -> Result<DataFrame, (&'static str, String)> {
        let take = |rows: Vec<polars::prelude::IdxSize>| {
            df.take(&polars::prelude::IdxCa::from_vec("linhas".into(), rows)).map_err(|e| ("chartFilter", e.to_string()))
        };
        if filter.trim().is_empty() {
            return rows.map_or_else(|| Ok(df.clone()), take);
        }
        let candidates: Vec<polars::prelude::IdxSize> = rows.unwrap_or_else(|| (0..df.height() as polars::prelude::IdxSize).collect());
        let ((start, len), current) = self.engine.position();
        self.engine.capture_parent();
        self.engine.set_dataset(Some(df.clone()));
        let mut kept = Vec::with_capacity(candidates.len());
        let mut failure = None;
        for &row in &candidates {
            self.engine.set_row(Some(row as usize));
            match self.engine.eval(filter) {
                Ok(value) => match value.as_bool() {
                    Ok(true) => kept.push(row),
                    Ok(false) => {}
                    Err(_) => { failure = Some(super::chart::filter_error(row as usize + 1, "")); break; }
                },
                Err(e) => { failure = Some(super::chart::filter_error(row as usize + 1, &e.to_string())); break; }
            }
        }
        self.engine.clear_parent();
        self.engine.set_dataset(self.main.clone());
        self.engine.set_range(start, len);
        self.engine.set_row(current);
        if let Some(message) = failure {
            return Err(("chartFilter", message));
        }
        take(kept)
    }

    /// Tabelas usam seu próprio dataset; o contexto do relatório é restaurado ao final.
    fn render_table(&mut self, el: &ReportElement, spec: &TableSpec) -> Option<RenderedElement> {
        let Some(df) = self.data.datasets.get(&spec.data_source).cloned() else {
            self.warn(&el.id, format!("dataset '{}' não carregado", spec.data_source));
            return None;
        };
        let s = &el.style;
        let cell = |text: String, align: Align, bold: bool, bg: Option<String>| TableCell {
            text,
            colspan: 1,
            rowspan: 1,
            align: align_str(align).into(),
            bold,
            bg_color_hex: bg,
            text_color_hex: s.color.clone(),
        };
        let headers = vec![
            spec.columns
                .iter()
                .map(|c| cell(c.header.clone(), c.align, true, Some(spec.header_background.clone())))
                .collect(),
        ];

        let ((start, len), row) = self.engine.position();
        self.engine.set_dataset(Some(df.clone()));
        let mut rows = Vec::with_capacity(df.height());
        for r in 0..df.height() {
            self.engine.set_row(Some(r));
            let mut row = Vec::with_capacity(spec.columns.len());
            for c in &spec.columns {
                let text = match self.engine.eval_formatted(&c.expression, c.format.as_deref()) {
                    Ok(t) => t,
                    Err(e) => {
                        self.warn(&el.id, e);
                        "#ERRO".into()
                    }
                };
                row.push(cell(text, c.align, false, None));
            }
            rows.push(row);
        }
        let mut footers = Vec::new();
        if spec.columns.iter().any(|c| c.footer.is_some()) {
            self.engine.set_row(df.height().checked_sub(1));
            let mut row = Vec::new();
            for c in &spec.columns {
                let text = match &c.footer {
                    Some(f) => self.engine.eval_formatted(f, c.format.as_deref()).unwrap_or_else(|e| {
                        self.warn(&el.id, e);
                        "#ERRO".into()
                    }),
                    None => String::new(),
                };
                row.push(cell(text, c.align, true, Some(spec.header_background.clone())));
            }
            footers.push(row);
        }
        // restaura o contexto do dataset principal
        self.engine.set_dataset(self.main.clone());
        self.engine.set_range(start, len);
        self.engine.set_row(row);

        Some(RenderedElement::Table {
            x_mm: el.x,
            y_mm: el.y,
            columns_width_mm: spec.columns.iter().map(|c| c.width).collect(),
            headers,
            rows,
            footers,
            repeat_header: spec.repeat_header,
            font_family: s.font_family.clone(),
            font_size_pt: s.font_size,
            zebra_hex: spec.zebra_background.clone(),
        })
    }
}

impl ReportProcessor<'_> {
    /// Matrizes usam seu próprio dataset (como tabelas); o contexto do relatório é restaurado ao final.
    fn render_matrix(&mut self, el: &ReportElement, spec: &MatrixSpec) -> Option<RenderedElement> {
        let Some(df) = self.data.datasets.get(&spec.data_source).cloned() else {
            self.warn(&el.id, format!("dataset '{}' não carregado", spec.data_source));
            return None;
        };
        let height = df.height();
        let ((start, len), row) = self.engine.position();
        self.engine.set_dataset(Some(df));
        let style = super::matrix::CellStyle { text_color: el.style.color.clone() };
        let result = super::matrix::build(&mut self.engine, spec, height, &style);
        self.engine.set_dataset(self.main.clone());
        self.engine.set_range(start, len);
        self.engine.set_row(row);

        let table = match result {
            Ok(t) => t,
            Err(e) => {
                self.warn(&el.id, format!("matriz: {e}"));
                return None;
            }
        };
        for w in &table.warnings {
            self.warn(&el.id, w);
        }
        let width: f64 = table.columns_width_mm.iter().sum();
        let printable = self.def.page_geometry().printable_width();
        if el.x + width > printable + 0.5 {
            self.warn(&el.id, format!("matriz com {width:.1} mm ultrapassa a largura útil ({printable:.1} mm)"));
        }
        Some(RenderedElement::Table {
            x_mm: el.x,
            y_mm: el.y,
            columns_width_mm: table.columns_width_mm,
            headers: table.headers,
            rows: table.rows,
            footers: vec![],
            repeat_header: spec.repeat_header,
            font_family: el.style.font_family.clone(),
            font_size_pt: el.style.font_size,
            zebra_hex: None,
        })
    }
}

pub(super) fn align_str(a: Align) -> &'static str {
    match a {
        Align::Left => "left",
        Align::Center => "center",
        Align::Right => "right",
        Align::Justify => "justify",
    }
}

/// Estimativa conservadora de altura para texto com quebra automática (can-grow).
fn estimate_text_height(text: &str, width_mm: f64, font_pt: f64) -> f64 {
    let char_w = font_pt * PT_TO_MM * 0.5;
    let per_line = (width_mm / char_w).floor().max(1.0) as usize;
    let lines: usize = text.split('\n').map(|l| l.chars().count().div_ceil(per_line).max(1)).sum();
    lines as f64 * font_pt * PT_TO_MM * 1.25
}

#[cfg(test)]
mod tests;
