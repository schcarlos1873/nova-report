//! Valores do recurso de códigos de barras, independentes de motor (SRS §5.3).
//!
//! A codificação acontece fora do domínio, através da porta
//! [`BarcodeEncoder`](crate::ports::BarcodeEncoder). Aqui ficam apenas os dados
//! trocados com ela: o pedido, o resultado vetorial neutro (*plot*) e o erro.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Pedido de codificação de um símbolo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeRequest {
    /// Id da extensão (`publicador.nome`).
    pub extension: String,
    /// Id da simbologia em `contributes.symbologies` da extensão.
    pub symbology: String,
    /// Dados a codificar (UTF-8 ou binário).
    pub data: Vec<u8>,
    /// Opções validadas pelo `inputSchema` da simbologia. Repassadas ao motor.
    #[serde(default)]
    pub options: serde_json::Map<String, serde_json::Value>,
}

/// Representação vetorial neutra devolvida pelo codificador, em unidades do motor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BarcodePlot {
    pub width: f64,
    pub height: f64,
    pub rectangles: Vec<PlotRect>,
    pub hexagons: Vec<PlotHexagon>,
    pub circles: Vec<PlotCircle>,
    pub strings: Vec<PlotString>,
    /// Aviso do motor quando o símbolo foi gerado com ajustes (ex.: opção inválida
    /// corrigida, símbolo fora da norma). Vira aviso de render, não erro.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// `"foreground"` ou o nome de uma tinta (Ultracode).
    pub ink: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotHexagon {
    pub x: f64,
    pub y: f64,
    pub diameter: f64,
    pub rotation: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotCircle {
    pub x: f64,
    pub y: f64,
    pub diameter: f64,
    /// Espessura do contorno; `0` = círculo cheio.
    pub width: f64,
}

/// Texto legível (HRT) posicionado pelo motor.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotString {
    pub x: f64,
    pub y: f64,
    pub fsize: f64,
    pub width: f64,
    pub halign: i64,
    pub rotation: f64,
    pub text: String,
}

/// Códigos de erro estáveis da ABI v1 (SRS §5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EncodeErrorCode {
    // devolvidos pela extensão
    InvalidChar,
    InvalidCheckDigit,
    TooLong,
    InvalidOption,
    Unsupported,
    /// Mensagem em texto livre do motor (ex.: Zint), sem código estruturado.
    EncoderError,
    // gerados pelo host
    Timeout,
    OutOfMemory,
    BadOutput,
    ImportDenied,
    /// Extensão ou simbologia ausente, desativada ou com erro.
    ExtensionUnavailable,
}

impl EncodeErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidChar => "INVALID_CHAR",
            Self::InvalidCheckDigit => "INVALID_CHECK_DIGIT",
            Self::TooLong => "TOO_LONG",
            Self::InvalidOption => "INVALID_OPTION",
            Self::Unsupported => "UNSUPPORTED",
            Self::EncoderError => "ENCODER_ERROR",
            Self::Timeout => "TIMEOUT",
            Self::OutOfMemory => "OUT_OF_MEMORY",
            Self::BadOutput => "BAD_OUTPUT",
            Self::ImportDenied => "IMPORT_DENIED",
            Self::ExtensionUnavailable => "EXTENSION_UNAVAILABLE",
        }
    }

    /// Aceita os códigos da ABI; desconhecidos viram [`EncodeErrorCode::EncoderError`].
    pub fn parse(code: &str) -> Self {
        match code {
            "INVALID_CHAR" => Self::InvalidChar,
            "INVALID_CHECK_DIGIT" => Self::InvalidCheckDigit,
            "TOO_LONG" => Self::TooLong,
            "INVALID_OPTION" => Self::InvalidOption,
            "UNSUPPORTED" => Self::Unsupported,
            "TIMEOUT" => Self::Timeout,
            "OUT_OF_MEMORY" => Self::OutOfMemory,
            "BAD_OUTPUT" => Self::BadOutput,
            "IMPORT_DENIED" => Self::ImportDenied,
            "EXTENSION_UNAVAILABLE" => Self::ExtensionUnavailable,
            _ => Self::EncoderError,
        }
    }
}

/// Erro estruturado de codificação.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodeError {
    pub code: EncodeErrorCode,
    pub message: String,
    /// Posição (1-based) do caractere problemático, quando conhecida.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
}

impl EncodeError {
    pub fn new(code: EncodeErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), position: None }
    }
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.as_str(), self.message)?;
        if let Some(p) = self.position {
            write!(f, " (posição {p})")?;
        }
        Ok(())
    }
}

impl std::error::Error for EncodeError {}

/// Categoria da simbologia (agrupamento da toolbox).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SymbologyCategory {
    Linear,
    Matrix,
    Stacked,
    Composite,
    Postal,
}

/// Simbologia disponível, como o designer e a CLI a listam.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbologyDescriptor {
    pub extension: String,
    pub id: String,
    pub label: String,
    pub category: SymbologyCategory,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_xdim: Option<f64>,
    #[serde(default)]
    pub supports_circular: bool,
    #[serde(default)]
    pub supports_hrt: bool,
    #[serde(default)]
    pub experimental: bool,
    /// JSON Schema das opções (gera o formulário de propriedades no designer).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<serde_json::Value>,
    /// Valores padrão das opções declarados pela extensão.
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub defaults: serde_json::Map<String, serde_json::Value>,
    /// Valor de amostra válido (canvas do designer e testes), declarado pela extensão.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sample: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_round_trip() {
        for c in [
            EncodeErrorCode::InvalidChar,
            EncodeErrorCode::TooLong,
            EncodeErrorCode::Timeout,
            EncodeErrorCode::ExtensionUnavailable,
        ] {
            assert_eq!(EncodeErrorCode::parse(c.as_str()), c);
            assert_eq!(serde_json::to_value(c).unwrap(), serde_json::json!(c.as_str()));
        }
        assert_eq!(EncodeErrorCode::parse("whatever"), EncodeErrorCode::EncoderError);
    }

    #[test]
    fn plot_tolerates_missing_fields() {
        let p: BarcodePlot = serde_json::from_str(r#"{"width":2,"rectangles":[{"x":1}]}"#).unwrap();
        assert_eq!(p.width, 2.0);
        assert_eq!(p.rectangles[0].height, 0.0);
        assert!(p.hexagons.is_empty());
    }
}
