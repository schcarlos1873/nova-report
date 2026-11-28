//! Conversão CBOR ↔ JSON para a ABI do codificador.
//!
//! O CBOR de entrada (opções) é gerado a partir de `serde_json::Value`. O de saída
//! passa por `serde_json::Value` antes de virar [`BarcodePlot`], para aceitar números
//! inteiros ou de ponto flutuante indistintamente (motores diferentes emitem os dois).

use ciborium::Value as Cbor;
use nova_domain::barcode::{BarcodePlot, EncodeError, EncodeErrorCode};
use serde_json::Value as Json;

pub fn encode(value: &Json) -> Vec<u8> {
    let mut out = Vec::new();
    ciborium::into_writer(value, &mut out).expect("serializar JSON em CBOR não falha");
    out
}

pub fn to_json(v: Cbor) -> Option<Json> {
    Some(match v {
        Cbor::Null => Json::Null,
        Cbor::Bool(b) => Json::Bool(b),
        Cbor::Integer(i) => {
            let i: i128 = i.into();
            if let Ok(n) = i64::try_from(i) {
                Json::from(n)
            } else {
                Json::from(u64::try_from(i).ok()?)
            }
        }
        Cbor::Float(f) => serde_json::Number::from_f64(f).map(Json::Number)?,
        Cbor::Text(s) => Json::String(s),
        Cbor::Bytes(b) => Json::Array(b.into_iter().map(Json::from).collect()),
        Cbor::Array(a) => Json::Array(a.into_iter().map(to_json).collect::<Option<_>>()?),
        Cbor::Map(m) => {
            let mut obj = serde_json::Map::new();
            for (k, v) in m {
                let k = match k {
                    Cbor::Text(s) => s,
                    other => to_json(other)?.to_string(),
                };
                obj.insert(k, to_json(v)?);
            }
            Json::Object(obj)
        }
        Cbor::Tag(_, inner) => to_json(*inner)?,
        _ => return None,
    })
}

pub fn decode_plot(bytes: &[u8]) -> Result<BarcodePlot, EncodeError> {
    let bad = |m: String| EncodeError::new(EncodeErrorCode::BadOutput, format!("resultado da extensão inválido: {m}"));
    let value: Cbor = ciborium::from_reader(bytes).map_err(|e| bad(format!("CBOR ilegível ({e})")))?;
    let json = to_json(value).ok_or_else(|| bad("valor CBOR sem equivalente JSON".into()))?;
    if !json.is_object() {
        return Err(bad("esperado um mapa com width, height e formas".into()));
    }
    serde_json::from_value(json).map_err(|e| bad(e.to_string()))
}

/// Erro devolvido pela extensão: CBOR `{code, message, position?}` ou texto UTF-8 (Zint).
pub fn decode_guest_error(payload: &[u8]) -> EncodeError {
    let structured = ciborium::from_reader::<Cbor, _>(payload).ok().and_then(to_json);
    if let Some(Json::Object(o)) = structured {
        if let Some(message) = o.get("message").and_then(Json::as_str) {
            return EncodeError {
                code: EncodeErrorCode::parse(o.get("code").and_then(Json::as_str).unwrap_or("")),
                message: message.to_string(),
                position: o.get("position").and_then(Json::as_u64).and_then(|p| u32::try_from(p).ok()),
            };
        }
    }
    let text = String::from_utf8_lossy(payload).trim().to_string();
    EncodeError::new(EncodeErrorCode::EncoderError, if text.is_empty() { "erro sem mensagem".into() } else { text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plot_accepts_integers_and_floats() {
        let bytes = encode(&serde_json::json!({
            "width": 10, "height": 2.5,
            "rectangles": [{ "x": 0, "y": 0, "width": 1, "height": 2.5, "ink": "foreground" }]
        }));
        let p = decode_plot(&bytes).unwrap();
        assert_eq!((p.width, p.height), (10.0, 2.5));
        assert_eq!(p.rectangles.len(), 1);
    }

    #[test]
    fn guest_error_structured_and_text() {
        let e = decode_guest_error(&encode(&serde_json::json!({ "code": "INVALID_CHAR", "message": "x", "position": 3 })));
        assert_eq!((e.code, e.position), (EncodeErrorCode::InvalidChar, Some(3)));
        let e = decode_guest_error(b"Error 800: Invalid character in data");
        assert_eq!(e.code, EncodeErrorCode::EncoderError);
        assert!(e.message.contains("Invalid character"));
    }

    #[test]
    fn non_map_output_is_bad_output() {
        assert_eq!(decode_plot(&encode(&serde_json::json!([1, 2]))).unwrap_err().code, EncodeErrorCode::BadOutput);
        assert_eq!(decode_plot(b"\xff\x00").unwrap_err().code, EncodeErrorCode::BadOutput);
    }
}
