#!/usr/bin/env python3
"""Gera crates/nova-extensions/builtin/nova.barcode-zint/extension.json a partir do catálogo
abaixo (SRS §6: simbologias suportadas pelo Zint 2.16.0). Preserva o `integrity` atual.

Uso: python3 tools/zint-wasm/manifest.py
Cada simbologia traz `samples` (valor válido) usado pelos testes e pela amostra do canvas."""
import json, pathlib

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "crates/nova-extensions/builtin/nova.barcode-zint/extension.json"

def lin(extra=None):
    p = {"show-hrt": {"type": "boolean", "title": "Texto legível"},
         "quiet-zones": {"type": "boolean", "title": "Zona de silêncio"},
         "text-gap": {"type": "number", "minimum": 0, "title": "Espaço barra-texto (módulos)"}}
    p.update(extra or {})
    return p

def two_d(extra=None):
    p = {"quiet-zones": {"type": "boolean", "title": "Zona de silêncio"}}
    p.update(extra or {})
    return p

CHECK43 = {"option-2": {"type": "integer", "enum": [0, 1], "title": "Dígito verificador mod 43 (1 = incluir)"}}
GS1IN = {"input-mode": {"enum": ["unicode", "data", "gs1"], "title": "Modo de entrada"},
         "gs1-parens": {"type": "boolean", "title": "AIs GS1 entre parênteses"}}
PRIMARY = {"primary": {"type": "string", "title": "Parte linear (primary)"}}
ADDON_GAP = {"option-2": {"type": "integer", "minimum": 7, "maximum": 12, "title": "Espaço do add-on (módulos)"}}

# id, label, categoria, norma, motor, amostra, extras
S = [
  # ---- lineares (SRS §3.1)
  dict(id="code128", label="Code 128", cat="linear", std="ISO/IEC 15417", eng="CODE128", sample="NOVA-0001234",
       aliases=["Code 128 A/B/C", "BarcodeC128B", "BarcodeC128C"], circ=True, props=lin()),
  dict(id="gs1-128", label="GS1-128", cat="linear", std="GS1 General Specifications", eng="GS1_128",
       sample="(01)09501101020917(10)ABC123", aliases=["UCC/EAN-128", "EAN-128"], props=lin(), defaults={"gs1-parens": True}),
  dict(id="code39", label="Code 39", cat="linear", std="ISO/IEC 16388", eng="CODE39", sample="CODE39-123",
       aliases=["Code 3 of 9", "USD-3", "LOGMARS"], circ=True, props=lin(CHECK43)),
  dict(id="code39ext", label="Code 39 Full ASCII", cat="linear", std="ISO/IEC 16388 (Full ASCII)", eng="EXCODE39",
       sample="Nova-39", aliases=["Code 39 Extended", "Extended Code 39"], circ=True, props=lin(CHECK43)),
  dict(id="code93", label="Code 93", cat="linear", std="AIM USS-93", eng="CODE93", sample="NOVA93",
       aliases=["USS-93"], circ=True, props=lin()),
  dict(id="code11", label="Code 11", cat="linear", std="AIM USD-8", eng="CODE11", sample="0123-4567",
       aliases=["USD-8"], props=lin({"option-2": {"type": "integer", "enum": [0, 1, 2], "title": "Dígitos verificadores (0 = 2, 1 = 1, 2 = nenhum)"}})),
  dict(id="codabar", label="Codabar", cat="linear", std="AIM USS-Codabar / EN 798", eng="CODABAR", sample="A123456B",
       aliases=["NW-7", "Code 2 of 7", "Monarch"], circ=True,
       props=lin({"option-2": {"type": "integer", "enum": [0, 1], "title": "Dígito verificador mod 16 (1 = incluir)"}})),
  dict(id="ean13", label="EAN-13", cat="linear", std="ISO/IEC 15420", eng="EAN13", sample="789123456789",
       aliases=["JAN-13", "JAN", "GTIN-13"], props=lin(ADDON_GAP)),
  dict(id="ean8", label="EAN-8", cat="linear", std="ISO/IEC 15420", eng="EAN8", sample="9638507",
       aliases=["JAN-8", "GTIN-8"], props=lin(ADDON_GAP)),
  dict(id="upca", label="UPC-A", cat="linear", std="ISO/IEC 15420", eng="UPCA", sample="01234567890",
       aliases=["GTIN-12"], props=lin(ADDON_GAP)),
  dict(id="upce", label="UPC-E", cat="linear", std="ISO/IEC 15420", eng="UPCE", sample="0123456",
       props=lin(ADDON_GAP)),
  dict(id="ean-addon2", label="Add-on EAN/UPC (2 dígitos)", cat="linear", std="ISO/IEC 15420", eng="EAN_2ADDON",
       sample="12", aliases=["EAN-2", "suplemento"], props=lin()),
  dict(id="ean-addon5", label="Add-on EAN/UPC (5 dígitos)", cat="linear", std="ISO/IEC 15420", eng="EAN_5ADDON",
       sample="52495", aliases=["EAN-5", "suplemento"], props=lin()),
  dict(id="msi", label="MSI Plessey", cat="linear", std="sem norma ISO (MSI Data Corp.)", eng="MSI_PLESSEY",
       sample="1234567", aliases=["Modified Plessey"],
       props=lin({"option-2": {"type": "integer", "enum": [0, 1, 2, 3, 4, 5, 6], "title": "Verificador (0 nenhum, 1 mod 10, 2 mod 10/10, 3 mod 11, 4 mod 11/10, 5 mod 11 NCR, 6 mod 11/10 NCR)"}})),
  dict(id="plessey", label="Plessey (UK)", cat="linear", std="sem norma ISO", eng="PLESSEY", sample="01234ABCD",
       aliases=["UK Plessey"], props=lin()),
  dict(id="telepen", label="Telepen", cat="linear", std="SB Electronic Systems", eng="TELEPEN", sample="NOVA",
       aliases=["Telepen Alpha"], props=lin()),
  dict(id="telepen-num", label="Telepen Numérico", cat="linear", std="SB Electronic Systems", eng="TELEPEN_NUM",
       sample="123456", props=lin()),
  dict(id="bc412", label="BC412", cat="linear", std="SEMI T1-95", eng="BC412", sample="AQ45670", aliases=["IBM BC412"],
       props=lin()),
  dict(id="channel", label="Channel Code", cat="linear", std="ANSI/AIM BC12", eng="CHANNEL", sample="3493",
       props=lin({"option-2": {"type": "integer", "minimum": 3, "maximum": 8, "title": "Número de canais"}})),
  dict(id="dbar-omni", label="GS1 DataBar Omnidirecional", cat="linear", std="ISO/IEC 24724", eng="DBAR_OMN",
       sample="0950110102091", aliases=["RSS-14", "DataBar"], props=lin()),
  dict(id="dbar-ltd", label="GS1 DataBar Limited", cat="linear", std="ISO/IEC 24724", eng="DBAR_LTD",
       sample="0950110102091", aliases=["RSS Limited"], props=lin()),
  dict(id="dbar-exp", label="GS1 DataBar Expanded", cat="linear", std="ISO/IEC 24724", eng="DBAR_EXP",
       sample="(01)09501101020917(3103)000123", aliases=["RSS Expanded"], props=lin(), defaults={"gs1-parens": True}),
  # ---- família 2 de 5 (SRS §3.2)
  dict(id="itf", label="Interleaved 2 of 5", cat="linear", std="ISO/IEC 16390", eng="C25INTER", sample="12345678",
       aliases=["ITF", "I2of5"], circ=True,
       props=lin({"option-2": {"type": "integer", "enum": [0, 1, 2], "title": "Verificador (0 nenhum, 1 mod 10, 2 mod 10 oculto)"}})),
  dict(id="itf14", label="ITF-14", cat="linear", std="GS1 General Specifications", eng="ITF14", sample="1540014128876",
       aliases=["SCC-14"], props=lin()),
  dict(id="dun14", label="DUN-14", cat="linear", std="GS1 (GTIN-14) · perfil de ITF-14", eng="ITF14",
       sample="1789123456789", aliases=["GTIN-14 em ITF-14"], props=lin()),
  dict(id="c25standard", label="Standard 2 of 5", cat="linear", std="sem norma ISO (no Zint: Matrix 2 of 5)",
       eng="C25STANDARD", sample="12345678", aliases=["Matrix 2 of 5", "Code 2 of 5 Matrix"], props=lin()),
  dict(id="c25ind", label="Industrial 2 of 5", cat="linear", std="sem norma ISO", eng="C25IND", sample="12345678",
       aliases=["Code 2 of 5", "Discrete 2 of 5"], props=lin()),
  dict(id="c25logic", label="Datalogic 2 of 5", cat="linear", std="sem norma ISO", eng="C25LOGIC", sample="12345678",
       aliases=["China Post"], props=lin()),
  dict(id="c25iata", label="IATA 2 of 5", cat="linear", std="IATA", eng="C25IATA", sample="12345678",
       aliases=["Airline 2 of 5"], props=lin()),
  # ---- 2D matriz (SRS §3.5)
  dict(id="qrcode", label="QR Code", cat="matrix", std="ISO/IEC 18004", eng="QRCODE", sample="https://example.com/amostra",
       aliases=["GS1 QR"],
       props=two_d({"option-1": {"type": "integer", "enum": [1, 2, 3, 4], "title": "Correção de erro (1=L, 2=M, 3=Q, 4=H)"},
                    "option-2": {"type": "integer", "minimum": 1, "maximum": 40, "title": "Versão (tamanho)"}, **GS1IN})),
  dict(id="microqr", label="Micro QR", cat="matrix", std="ISO/IEC 18004", eng="MICROQR", sample="12345",
       props=two_d({"option-1": {"type": "integer", "enum": [1, 2, 3], "title": "Correção de erro (1=L, 2=M, 3=Q)"},
                    "option-2": {"type": "integer", "minimum": 1, "maximum": 4, "title": "Versão (M1–M4)"}})),
  dict(id="rmqr", label="rMQR", cat="matrix", std="ISO/IEC 23941", eng="RMQR", sample="NOVA123",
       aliases=["QR retangular"],
       props=two_d({"option-1": {"type": "integer", "enum": [2, 4], "title": "Correção de erro (2=M, 4=H)"},
                    "option-2": {"type": "integer", "minimum": 1, "maximum": 38, "title": "Tamanho"}})),
  dict(id="datamatrix", label="Data Matrix", cat="matrix", std="ISO/IEC 16022", eng="DATAMATRIX", sample="NOVA REPORT 123",
       aliases=["ECC 200", "GS1 DataMatrix", "DMRE"],
       props=two_d({"option-2": {"type": "integer", "minimum": 1, "maximum": 48, "title": "Tamanho (1 = 10x10 … 24 = 144x144; 25+ retangulares/DMRE)"},
                    "option-3": {"type": "integer", "enum": [0, 100, 101], "title": "Formas (0 todas, 100 só quadradas, 101 permitir DMRE)"}, **GS1IN})),
  dict(id="aztec", label="Aztec Code", cat="matrix", std="ISO/IEC 24778", eng="AZTEC", sample="NOVA REPORT 123",
       props=two_d({"option-1": {"type": "integer", "enum": [1, 2, 3, 4], "title": "Correção de erro (1=10% … 4=50%)"},
                    "option-2": {"type": "integer", "minimum": 1, "maximum": 36, "title": "Tamanho"}, **GS1IN})),
  dict(id="azrune", label="Aztec Runes", cat="matrix", std="ISO/IEC 24778", eng="AZRUNE", sample="123", props=two_d()),
  dict(id="maxicode", label="MaxiCode", cat="matrix", std="ISO/IEC 16023", eng="MAXICODE", sample="NOVA REPORT 123",
       aliases=["UPS"], props=two_d({"option-1": {"type": "integer", "enum": [2, 3, 4, 5, 6], "title": "Modo (4 = padrão)"},
                                     "primary": {"type": "string", "title": "Mensagem primária (modos 2 e 3)"}})),
  dict(id="gridmatrix", label="Grid Matrix", cat="matrix", std="AIMD014", eng="GRIDMATRIX", sample="NOVA REPORT",
       props=two_d({"option-1": {"type": "integer", "minimum": 1, "maximum": 5, "title": "Correção de erro"}})),
  dict(id="hanxin", label="Han Xin", cat="matrix", std="ISO/IEC 20830", eng="HANXIN", sample="NOVA REPORT",
       aliases=["Chinese Sensible"], props=two_d({"option-1": {"type": "integer", "enum": [1, 2, 3, 4], "title": "Correção de erro (L1–L4)"}})),
  dict(id="dotcode", label="DotCode", cat="matrix", std="AIM ISS DotCode", eng="DOTCODE", sample="NOVA 123",
       props=two_d({"dot-size": {"type": "number", "minimum": 0.01, "maximum": 1, "title": "Tamanho do ponto (fração do módulo)"}, **GS1IN})),
  # ---- empilhados (SRS §3.5)
  dict(id="pdf417", label="PDF417", cat="stacked", std="ISO/IEC 15438", eng="PDF417", sample="NOVA REPORT PDF417 1234567890",
       props=two_d({"option-1": {"type": "integer", "minimum": 0, "maximum": 8, "title": "Nível de segurança (ECC)"},
                    "option-2": {"type": "integer", "minimum": 1, "maximum": 30, "title": "Colunas de dados"}})),
  dict(id="pdf417comp", label="Compact PDF417", cat="stacked", std="ISO/IEC 15438", eng="PDF417COMP", sample="NOVA 1234",
       aliases=["Truncated PDF417"], props=two_d({"option-2": {"type": "integer", "minimum": 1, "maximum": 30, "title": "Colunas de dados"}})),
  dict(id="micropdf417", label="MicroPDF417", cat="stacked", std="ISO/IEC 24728", eng="MICROPDF417", sample="NOVA 1234",
       props=two_d({"option-2": {"type": "integer", "minimum": 1, "maximum": 4, "title": "Colunas"}})),
  dict(id="codablockf", label="Codablock F", cat="stacked", std="AIM ISS Codablock F", eng="CODABLOCKF",
       sample="NOVA CODABLOCK F 123", props=two_d({"option-1": {"type": "integer", "minimum": 1, "maximum": 44, "title": "Linhas"}})),
  dict(id="code16k", label="Code 16K", cat="stacked", std="AIM USS-16K / EN 12323", eng="CODE16K", sample="NOVA16K", props=two_d()),
  dict(id="code49", label="Code 49", cat="stacked", std="AIM USS-49", eng="CODE49", sample="NOVA49", props=two_d()),
  dict(id="dbar-stk", label="GS1 DataBar Empilhado", cat="stacked", std="ISO/IEC 24724", eng="DBAR_STK",
       sample="0950110102091", aliases=["RSS-14 Stacked"], props=two_d()),
  dict(id="dbar-omnstk", label="GS1 DataBar Empilhado Omni", cat="stacked", std="ISO/IEC 24724", eng="DBAR_OMNSTK",
       sample="0950110102091", aliases=["RSS-14 Stacked Omnidirectional"], props=two_d()),
  dict(id="dbar-expstk", label="GS1 DataBar Expanded Empilhado", cat="stacked", std="ISO/IEC 24724", eng="DBAR_EXPSTK",
       sample="(01)09501101020917(3103)000123", aliases=["RSS Expanded Stacked"], props=two_d(), defaults={"gs1-parens": True}),
]

# ---- compostos GS1 (SRS §3.5, ISO/IEC 24723): o valor é a parte 2D (CC); a linear vai em `primary`
CC = [
  ("gs1-128-cc", "GS1-128 Composite", "GS1_128_CC", "(01)09501101020917"),
  ("ean13-cc", "EAN-13 Composite", "EAN13_CC", "331234567890"),
  ("ean8-cc", "EAN-8 Composite", "EAN8_CC", "1234567"),
  ("upca-cc", "UPC-A Composite", "UPCA_CC", "01234567890"),
  ("upce-cc", "UPC-E Composite", "UPCE_CC", "0123456"),
  ("dbar-omni-cc", "GS1 DataBar Omni Composite", "DBAR_OMN_CC", "(01)03612345678904"),
  ("dbar-ltd-cc", "GS1 DataBar Limited Composite", "DBAR_LTD_CC", "(01)03512345678907"),
  ("dbar-exp-cc", "GS1 DataBar Expanded Composite", "DBAR_EXP_CC", "(01)09501101020917(3103)000123"),
  ("dbar-stk-cc", "GS1 DataBar Empilhado Composite", "DBAR_STK_CC", "(01)03612345678904"),
  ("dbar-omnstk-cc", "GS1 DataBar Empilhado Omni Composite", "DBAR_OMNSTK_CC", "(01)03612345678904"),
  ("dbar-expstk-cc", "GS1 DataBar Expanded Empilhado Composite", "DBAR_EXPSTK_CC", "(01)09501101020917(3103)000123"),
]
for cid, label, eng, primary in CC:
    S.append(dict(id=cid, label=label, cat="composite", std="ISO/IEC 24723", eng=eng, sample="(99)1234-ABCD",
                  aliases=["CC-A", "CC-B", "CC-C", "GS1 Composite"],
                  props=two_d({**PRIMARY, "option-1": {"type": "integer", "enum": [1, 2, 3], "title": "Componente 2D (1=CC-A, 2=CC-B, 3=CC-C)"},
                               "gs1-parens": {"type": "boolean", "title": "AIs GS1 entre parênteses"}}),
                  defaults={"primary": primary, "gs1-parens": True}))

def entry(s):
    linear = s["cat"] == "linear"
    e = {"id": s["id"], "label": s["label"], "category": s["cat"], "standard": s["std"]}
    if s.get("aliases"): e["aliases"] = s["aliases"]
    e["engineSymbology"] = s["eng"]
    e["supportsCircular"] = bool(s.get("circ"))
    e["supportsHrt"] = linear
    d = {"quiet-zones": True}
    d.update(s.get("defaults", {}))
    e["defaults"] = d
    e["inputSchema"] = {"type": "object", "additionalProperties": False, "properties": s["props"]}
    e["samples"] = s["sample"]
    return e

cur = json.loads(OUT.read_text())
cur["description"] = (f"Zint 2.16.0 (libzint, BSD-3-Clause) compilado para WASM em tools/zint-wasm. "
                      f"{len(S)} simbologias do SRS §6: lineares, família 2 de 5, 2D matriz, empilhados e compostos GS1.")
cur["contributes"]["symbologies"] = [entry(s) for s in S]
OUT.write_text(json.dumps(cur, ensure_ascii=False, indent=2) + "\n")
print(len(S), "simbologias")
