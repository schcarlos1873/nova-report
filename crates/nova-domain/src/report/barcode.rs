//! Elemento Barcode do `.nrep` (SRS §5.1, D-09, D-13).
//!
//! Só descreve o símbolo. A codificação acontece pela porta
//! [`BarcodeEncoder`](crate::ports::BarcodeEncoder), e a geometria na engine.

use serde::{Deserialize, Serialize};

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Extensão e simbologia que codificam o elemento.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbologyRef {
    /// Id da extensão (`publicador.nome`).
    pub extension: String,
    /// Versão mínima exigida da extensão (semver), quando relevante.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_version: Option<String>,
    /// Id da simbologia em `contributes.symbologies`.
    pub id: String,
    /// Perfil de aplicação (ex.: `dun14`), quando houver.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Como interpretar `value` (D-13).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueKind {
    /// Texto fixo, sem aspas.
    #[default]
    Text,
    /// Expressão Rhai (`Fields.x`, `Params.y`, concatenações...).
    Expression,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SizeMode {
    /// Largura do módulo (X) fixa, em mm; a largura do símbolo é derivada.
    #[default]
    Xdim,
    /// Ajusta o símbolo à caixa mantendo a proporção.
    Fit,
    /// Estica o símbolo para preencher a caixa (não recomendado para 2D).
    Stretch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BarcodeSize {
    pub mode: SizeMode,
    /// X-dimension em mm (modo `xdim`).
    pub xdim: f64,
}

impl Default for BarcodeSize {
    fn default() -> Self {
        Self { mode: SizeMode::Xdim, xdim: 0.33 }
    }
}

/// Variante de renderização (RF-BC-ROT-02). Circular só para simbologias lineares.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BarcodeLayout {
    #[default]
    Linear,
    #[serde(rename_all = "camelCase")]
    Circular {
        /// Raio interno, em mm.
        inner_radius: f64,
        /// Raio externo, em mm.
        outer_radius: f64,
        /// Ângulo inicial em graus (0 = topo, sentido horário).
        #[serde(default)]
        start_angle: f64,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HrtPosition {
    #[default]
    Below,
    Above,
}

/// Texto legível (HRT).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct HrtSpec {
    pub show: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub position: HrtPosition,
    /// Texto alternativo: expressão Rhai (ex.: `"(01)" + Fields.gtin`). `None` = dados codificados.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// Tamanho em pt. `None` = tamanho proporcional ao módulo, definido pelo motor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
}

impl Default for HrtSpec {
    fn default() -> Self {
        Self { show: true, position: HrtPosition::Below, text: None, font_family: None, font_size: None }
    }
}

/// Modo de desenho (RF-BC-OWN-03). `font` chega na fase 10.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RenderMode {
    #[default]
    Vector,
    Font,
}

fn black() -> String {
    "#000000".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BarcodeSpec {
    pub symbology: SymbologyRef,
    #[serde(default, skip_serializing_if = "is_default")]
    pub value_kind: ValueKind,
    pub value: String,
    /// Opções da simbologia (validadas pelo `inputSchema` da extensão). Chaves
    /// desconhecidas pela versão local são preservadas (RF-BC-MISS-03).
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub options: serde_json::Map<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub size: BarcodeSize,
    /// 0, 90, 180 ou 270 graus.
    #[serde(default, skip_serializing_if = "is_default")]
    pub rotation: u16,
    #[serde(default, skip_serializing_if = "is_default")]
    pub layout: BarcodeLayout,
    #[serde(default, skip_serializing_if = "is_default")]
    pub hrt: HrtSpec,
    #[serde(default = "black")]
    pub foreground: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub render: RenderMode,
}

impl BarcodeSpec {
    /// Code 128 da extensão Zint embutida, com texto fixo.
    pub fn code128(value: impl Into<String>) -> Self {
        Self {
            symbology: SymbologyRef {
                extension: "nova.barcode-zint".into(),
                min_version: None,
                id: "code128".into(),
                profile: None,
            },
            value_kind: ValueKind::Text,
            value: value.into(),
            options: Default::default(),
            size: BarcodeSize::default(),
            rotation: 0,
            layout: BarcodeLayout::Linear,
            hrt: HrtSpec::default(),
            foreground: black(),
            background: None,
            render: RenderMode::Vector,
        }
    }

    /// Expressões Rhai do elemento (valor e HRT alternativo), para checagem de sintaxe.
    pub fn expressions(&self) -> Vec<(&'static str, &str)> {
        let mut v = Vec::new();
        if self.value_kind == ValueKind::Expression {
            v.push(("value", self.value.as_str()));
        }
        if let Some(t) = &self.hrt.text {
            v.push(("hrt.text", t.as_str()));
        }
        v
    }

    /// Regras estruturais, independentes de motor. Mensagens em pt-BR.
    pub fn structural_issues(&self) -> Vec<(bool, String)> {
        self.structural_issues_coded().into_iter().map(|(e, _, _, m)| (e, m)).collect()
    }

    /// Como [`BarcodeSpec::structural_issues`], com código e parâmetros para tradução na interface.
    pub fn structural_issues_coded(&self) -> Vec<(bool, &'static str, Vec<(&'static str, String)>, String)> {
        let mut out = Vec::new(); // (é erro?, código, parâmetros, mensagem)
        if self.symbology.extension.trim().is_empty() || self.symbology.id.trim().is_empty() {
            out.push((true, "barcodeNoSymbology", vec![], "código de barras sem extensão ou simbologia".into()));
        }
        if self.value.trim().is_empty() {
            out.push((true, "barcodeNoValue", vec![], "código de barras sem valor".into()));
        }
        if self.size.mode == SizeMode::Xdim && !(self.size.xdim.is_finite() && self.size.xdim > 0.0) {
            out.push((true, "barcodeXdimPositive", vec![], "módulo (X) deve ser maior que zero".into()));
        }
        if !matches!(self.rotation, 0 | 90 | 180 | 270) {
            out.push((
                true,
                "barcodeInvalidRotation",
                vec![("rotation", self.rotation.to_string())],
                format!("rotação {}° inválida (use 0, 90, 180 ou 270)", self.rotation),
            ));
        }
        if let BarcodeLayout::Circular { inner_radius, outer_radius, .. } = self.layout {
            if !(inner_radius > 0.0 && outer_radius > inner_radius) {
                out.push((true, "barcodeCircularRadii", vec![], "modo circular: o raio externo deve ser maior que o interno, e ambos > 0".into()));
            }
        }
        if self.render == RenderMode::Font {
            out.push((false, "barcodeFontMode", vec![], "modo fonte ainda não disponível: será desenhado em modo vetorial".into()));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_json_uses_defaults_and_round_trips() {
        let json = r#"{"symbology":{"extension":"nova.barcode-zint","id":"code128"},"value":"ABC"}"#;
        let spec: BarcodeSpec = serde_json::from_str(json).unwrap();
        assert_eq!(spec, BarcodeSpec::code128("ABC"));
        // padrões omitidos na gravação, exceto a cor (explícita no .nrep)
        let out = serde_json::to_value(&spec).unwrap();
        assert_eq!(
            out,
            serde_json::json!({"symbology":{"extension":"nova.barcode-zint","id":"code128"},"value":"ABC","foreground":"#000000"})
        );
    }

    #[test]
    fn full_json_round_trips_and_preserves_unknown_options() {
        let json = serde_json::json!({
            "symbology": {"extension": "nova.barcode-zint", "minVersion": "1.0.0", "id": "qrcode", "profile": null},
            "valueKind": "expression", "value": "Fields.lote",
            "options": {"option-1": 4, "opcao-futura": {"x": 1}},
            "size": {"mode": "fit", "xdim": 0.5},
            "rotation": 90,
            "layout": {"kind": "circular", "innerRadius": 8, "outerRadius": 14, "startAngle": 45},
            "hrt": {"show": false, "position": "above", "text": "\"L \" + Fields.lote", "fontFamily": "OCR-B", "fontSize": 7},
            "foreground": "#112233", "background": "#ffffff", "render": "font"
        });
        let spec: BarcodeSpec = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(spec.options["opcao-futura"], serde_json::json!({"x": 1}));
        let again: BarcodeSpec = serde_json::from_value(serde_json::to_value(&spec).unwrap()).unwrap();
        assert_eq!(again, spec);
        assert_eq!(spec.expressions().len(), 2);
    }

    #[test]
    fn structural_rules() {
        let mut s = BarcodeSpec::code128("");
        s.rotation = 45;
        s.size.xdim = 0.0;
        s.layout = BarcodeLayout::Circular { inner_radius: 10.0, outer_radius: 5.0, start_angle: 0.0 };
        let msgs: Vec<String> = s.structural_issues().into_iter().map(|(_, m)| m).collect();
        assert_eq!(msgs.len(), 4, "{msgs:?}");
    }
}

#[cfg(test)]
mod compatibility {
    use crate::report::ReportDefinition;

    /// D-09: sem versão nova de schema. Todo `.nrep` existente abre, e salvar não muda
    /// nada além do que o formato canônico já mudava antes do barcode.
    #[test]
    fn existing_examples_open_and_round_trip() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let mut n = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("nrep") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let def = ReportDefinition::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert_eq!(def.schema_version, "1.0", "{}", path.display());
            let again = ReportDefinition::from_json(&serde_json::to_string(&def).unwrap()).unwrap();
            assert_eq!(serde_json::to_value(&again).unwrap(), serde_json::to_value(&def).unwrap(), "{}", path.display());
            n += 1;
        }
        assert!(n >= 5, "exemplos encontrados: {n}");
    }
}
