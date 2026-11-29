//! Extensão embutida `nova.barcode-zint`: carga, ida e volta (codificar → rasterizar →
//! decodificar com rxing), erros estruturados e limites (regra 5 da skill, D-03).

use nova_domain::barcode::{BarcodePlot, EncodeErrorCode, EncodeRequest};
use nova_domain::ports::BarcodeEncoder;
use nova_extensions::{ExtensionRegistry, ExtensionState, RegistryConfig, SandboxLimits, ZINT_ID, integrity};

fn registry() -> ExtensionRegistry {
    let mut cfg = RegistryConfig::new(Vec::new(), env!("CARGO_PKG_VERSION"));
    cfg.builtins = nova_extensions::builtin_extensions();
    ExtensionRegistry::load(&cfg)
}

fn req(symbology: &str, data: &str, options: serde_json::Value) -> EncodeRequest {
    EncodeRequest {
        extension: ZINT_ID.into(),
        symbology: symbology.into(),
        data: data.as_bytes().to_vec(),
        options: options.as_object().cloned().unwrap_or_default(),
    }
}

/// Rasteriza o plot (só retângulos e hexágonos aproximados por quadrados) em escala de cinza.
fn raster(p: &BarcodePlot, px: f64) -> (Vec<u8>, u32, u32) {
    let margin = 10.0;
    let (w, h) = (((p.width + 2.0 * margin) * px) as u32, ((p.height + 2.0 * margin) * px) as u32);
    let mut img = vec![255u8; (w * h) as usize];
    let mut fill = |x0: f64, y0: f64, x1: f64, y1: f64| {
        let (x0, y0) = (((x0 + margin) * px).round() as u32, ((y0 + margin) * px).round() as u32);
        let (x1, y1) = (((x1 + margin) * px).round() as u32, ((y1 + margin) * px).round() as u32);
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                img[(y * w + x) as usize] = 0;
            }
        }
    };
    for r in &p.rectangles {
        fill(r.x, r.y, r.x + r.width, r.y + r.height);
    }
    for c in &p.hexagons {
        let r = c.diameter / 2.0;
        fill(c.x - r, c.y - r, c.x + r, c.y + r);
    }
    (img, w, h)
}

fn decode(p: &BarcodePlot) -> String {
    let (img, w, h) = raster(p, 4.0);
    rxing::helpers::detect_in_luma(img, w, h, None).expect("rxing decodifica").getText().to_string()
}

#[test]
fn builtin_zint_is_active_with_matching_integrity() {
    let reg = registry();
    let info = reg.infos().into_iter().find(|i| i.id == ZINT_ID).unwrap();
    assert_eq!(info.state, ExtensionState::Active, "{:?}", info.diagnostics);
    assert!(info.diagnostics.is_empty(), "{:?}", info.diagnostics);
    let ids: Vec<String> = reg.symbologies().into_iter().map(|s| s.id).collect();
    for id in ["code128", "code39", "code39ext", "gs1-128", "ean13", "itf14", "qrcode", "datamatrix", "pdf417", "ean13-cc"] {
        assert!(ids.iter().any(|x| x == id), "falta {id}");
    }
    let wasm = nova_extensions::ZINT.files.iter().find(|(p, _)| *p == "encoder.wasm").unwrap().1;
    assert_eq!(info.integrity.as_deref(), Some(integrity::compute(wasm).as_str()));
}

#[test]
fn round_trip_pilot_symbologies() {
    let reg = registry();
    let cases = [
        ("code128", "NOVA-REPORT-0001234", serde_json::json!({})),
        ("code128", "540123456789", serde_json::json!({ "show-hrt": false })), // trecho numérico → subconjunto C
        ("code39", "P14015248", serde_json::json!({})),
        ("qrcode", "https://example.com/lote/ABC123?q=42", serde_json::json!({ "option-1": 4 })),
        ("datamatrix", "P14015248Q900 Bobina 540", serde_json::json!({})),
    ];
    for (sym, data, opts) in cases {
        let plot = reg.encode(&req(sym, data, opts)).unwrap_or_else(|e| panic!("{sym}: {e}"));
        assert_eq!(decode(&plot), data, "{sym}");
    }
}

#[test]
fn units_are_modules_and_hrt_is_reported() {
    let plot = registry().encode(&req("code128", "NOVA", serde_json::json!({}))).unwrap();
    let narrowest = plot.rectangles.iter().map(|r| r.width).fold(f64::INFINITY, f64::min);
    assert_eq!(narrowest, 1.0, "escala 0.5: 1 unidade = 1 módulo");
    // Code 128: 11 módulos por caractere (start, 4 dados, verificador) + stop de 13
    let bars_span = plot.rectangles.iter().map(|r| r.x + r.width).fold(0.0, f64::max)
        - plot.rectangles.iter().map(|r| r.x).fold(f64::INFINITY, f64::min);
    assert_eq!(bars_span, 11.0 * 6.0 + 13.0);
    assert_eq!(plot.strings.len(), 1);
    assert_eq!(plot.strings[0].text, "NOVA");
    assert!(plot.width > bars_span, "zona de silêncio incluída");
}

#[test]
fn deterministic_output() {
    let reg = registry();
    let a = reg.encode(&req("qrcode", "determinismo", serde_json::json!({}))).unwrap();
    let b = reg.encode(&req("qrcode", "determinismo", serde_json::json!({}))).unwrap();
    assert_eq!(a, b);
}

#[test]
fn structured_errors() {
    let reg = registry();
    // acima da capacidade máxima do Data Matrix (144x144: 2.335 alfanuméricos)
    let e = reg.encode(&req("datamatrix", &"X".repeat(5000), serde_json::json!({}))).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::TooLong, "{e}");
    // tamanho fixo pequeno demais: o Zint recusa em vez de aumentar
    let e = reg.encode(&req("datamatrix", &"X".repeat(200), serde_json::json!({ "option-2": 1 }))).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::TooLong, "{e}");
    let e = reg.encode(&req("code128", "A", serde_json::json!({ "nao-existe": 1 }))).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::InvalidOption, "{e}");
    assert!(e.message.contains("nao-existe"), "{e}");
    // valores fora de faixa que o Zint 2.16 ignora (usa o padrão), sem erro nem aviso:
    // o símbolo continua decodificável. A validação pelo `inputSchema` (fase 6) os barra antes.
    for (sym, opts) in [
        ("qrcode", serde_json::json!({ "option-1": 9 })),
        ("datamatrix", serde_json::json!({ "option-2": 99 })),
    ] {
        let p = reg.encode(&req(sym, "NOVA", opts)).unwrap();
        assert_eq!(decode(&p), "NOVA");
        assert_eq!(p.warning, None);
    }
    let e = reg.encode(&req("code128", "", serde_json::json!({}))).unwrap_err();
    assert!(matches!(e.code, EncodeErrorCode::InvalidChar | EncodeErrorCode::TooLong), "{e}");
}

/// Calibra o combustível (T-03): o maior caso válido de referência (QR versão 40, ECC L,
/// ~2.900 bytes) deve caber com folga ≥ 10× no limite padrão.
#[test]
fn default_fuel_has_tenfold_headroom() {
    let data = "A".repeat(4000);
    let big = req("qrcode", &data, serde_json::json!({ "option-1": 1 }));
    let fits = |fuel: u64| {
        let mut cfg = RegistryConfig::new(Vec::new(), env!("CARGO_PKG_VERSION"));
        cfg.builtins = nova_extensions::builtin_extensions();
        cfg.limits = SandboxLimits { fuel, ..SandboxLimits::default() };
        match ExtensionRegistry::load(&cfg).encode(&big) {
            Ok(_) => true,
            Err(e) if e.code == EncodeErrorCode::Timeout => false,
            Err(e) => panic!("{e}"),
        }
    };
    let (mut lo, mut hi) = (1_000_000u64, SandboxLimits::default().fuel);
    assert!(fits(hi), "o caso de referência precisa caber no limite padrão");
    while hi - lo > hi / 50 {
        let mid = lo + (hi - lo) / 2;
        if fits(mid) { hi = mid } else { lo = mid }
    }
    println!("QR 40-L com 4000 caracteres alfanuméricos consome ~{hi} de combustível");
    assert!(SandboxLimits::default().fuel >= hi * 10, "limite padrão < 10× o maior caso ({hi})");
}

/// Dígito verificador mod 43 do Code 39 (ISO/IEC 16388, anexo).
fn mod43(data: &str) -> char {
    const SET: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ-. $/+%";
    let sum: usize = data.chars().map(|c| SET.find(c).unwrap()).sum();
    SET.chars().nth(sum % 43).unwrap()
}

#[test]
fn code39_check_digit_round_trip() {
    let reg = registry();
    let data = "SZ9A-0608 015001";
    let plot = reg.encode(&req("code39", data, serde_json::json!({ "option-2": 1 }))).unwrap();
    // o leitor devolve os dados + o verificador (não o remove sem configuração própria)
    assert_eq!(decode(&plot), format!("{data}{}", mod43(data)));
    let plain = reg.encode(&req("code39", data, serde_json::json!({}))).unwrap();
    assert_eq!(decode(&plain), data);
}

#[test]
fn code39_character_sets() {
    let reg = registry();
    // Code 39: 0-9, A-Z, espaço e - . $ / + %. O Zint converte minúsculas em maiúsculas…
    let up = reg.encode(&req("code39", "Bobina", serde_json::json!({}))).unwrap();
    assert_eq!(up.strings[0].text, "*BOBINA*", "o HRT do Zint mostra os asteriscos de start/stop");
    assert_eq!(decode(&up), "BOBINA");
    // …e recusa o que não existe no conjunto, com código estruturado
    let e = reg.encode(&req("code39", "LOTE#12", serde_json::json!({}))).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::InvalidChar, "{e}");
    // Full ASCII codifica minúsculas (pares de caracteres do Code 39)
    let full = reg.encode(&req("code39ext", "Bobina", serde_json::json!({}))).unwrap();
    let plain = reg.encode(&req("code39", "BOBINA", serde_json::json!({}))).unwrap();
    assert!(full.width > plain.width, "Full ASCII usa mais módulos para minúsculas");
}

/// SRS §6: toda simbologia declarada codifica a própria amostra (com os padrões do manifesto).
/// As que o rxing lê são decodificadas da imagem rasterizada (critério DEC); as demais ficam
/// para o teste diferencial contra a BWIPP (critério DIF, fase 8).
#[test]
fn every_declared_symbology_encodes_its_sample() {
    let reg = registry();
    let syms = reg.symbologies();
    assert!(syms.len() >= 59, "{} simbologias", syms.len());
    let decodable = [
        "code128", "gs1-128", "code39", "code93", "codabar", "ean13", "ean8", "upca", "upce", "itf", "itf14", "dun14",
        "telepen", "qrcode", "microqr", "rmqr", "datamatrix", "aztec", "pdf417", "dbar-omni", "dbar-exp",
    ];
    let mut failures = Vec::new();
    for s in &syms {
        let sample = s.sample.clone().unwrap_or_else(|| panic!("{} sem amostra", s.id));
        match reg.encode(&req(&s.id, &sample, serde_json::json!({}))) {
            Ok(plot) => {
                if plot.rectangles.is_empty() && plot.hexagons.is_empty() && plot.circles.is_empty() {
                    failures.push(format!("{}: símbolo vazio", s.id));
                }
                if decodable.contains(&s.id.as_str()) {
                    let (img, w, h) = raster(&plot, 4.0);
                    if rxing::helpers::detect_in_luma(img, w, h, None).is_err() {
                        failures.push(format!("{}: não decodificou", s.id));
                    }
                }
            }
            Err(e) => failures.push(format!("{} ({sample}): {e}", s.id)),
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
