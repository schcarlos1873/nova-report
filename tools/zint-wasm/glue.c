/*
 * Cola entre a libzint (BSD-3-Clause) e a ABI v1 de extensões do Nova Report
 * (`wasm-minimal-protocol` do Typst). Ver docs/barcode/SRS.md §5.3.
 *
 * Exporta:  int encode(int len_opcoes, int len_dados)
 * Importa:  typst_env.wasm_minimal_protocol_write_args_to_buffer(ptr)
 *           typst_env.wasm_minimal_protocol_send_result_to_host(ptr, len)
 *
 * Entrada 1 (CBOR, mapa): { "symbology": "CODE128", ...opções }. Chaves aceitas:
 *   symbology (texto: nome da constante BARCODE_* sem o prefixo, sem distinguir
 *   maiúsculas, `_` ou `-`; ou inteiro), height, scale, whitespace-width,
 *   whitespace-height, border-width, option-1, option-2, option-3, show-hrt,
 *   input-mode ("data" | "unicode" | "gs1" | inteiro), gs1-parens, escape, eci,
 *   primary, dot-size, text-gap, guard-descent, quiet-zones, no-quiet-zones,
 *   dotty, bind, box, bind-top.
 * Entrada 2: os dados (bytes).
 *
 * Saída 0 (CBOR): { width, height, rectangles: [{x,y,width,height,ink}],
 *   hexagons: [{x,y,diameter,rotation}], circles: [{x,y,diameter,width}],
 *   strings: [{x,y,fsize,width,halign,rotation,text}] }, em unidades do Zint.
 *   Escala padrão 0.5: 1 unidade = 1 módulo (X).
 * Saída ≠ 0 (CBOR): { code, message } com os códigos da ABI.
 *
 * Avisos do Zint (ex.: símbolo não conforme) vão em `warning` no mapa de saída.
 */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "zint.h"

__attribute__((import_module("typst_env"), import_name("wasm_minimal_protocol_write_args_to_buffer")))
extern void write_args(uint8_t *ptr);
__attribute__((import_module("typst_env"), import_name("wasm_minimal_protocol_send_result_to_host")))
extern void send_result(const uint8_t *ptr, size_t len);

/* ---------------------------------------------------------------- saída CBOR */

typedef struct { uint8_t *p; size_t len, cap; int oom; } buf_t;

static void put(buf_t *b, const void *src, size_t n) {
    if (b->oom) return;
    if (b->len + n > b->cap) {
        size_t cap = b->cap ? b->cap * 2 : 4096;
        while (cap < b->len + n) cap *= 2;
        uint8_t *np = realloc(b->p, cap);
        if (!np) { b->oom = 1; return; }
        b->p = np; b->cap = cap;
    }
    memcpy(b->p + b->len, src, n);
    b->len += n;
}

static void head(buf_t *b, int major, uint64_t v) {
    uint8_t h[9]; size_t n;
    if (v < 24) { h[0] = (uint8_t)(major << 5 | v); n = 1; }
    else if (v <= 0xff) { h[0] = (uint8_t)(major << 5 | 24); h[1] = (uint8_t)v; n = 2; }
    else if (v <= 0xffff) { h[0] = (uint8_t)(major << 5 | 25); h[1] = (uint8_t)(v >> 8); h[2] = (uint8_t)v; n = 3; }
    else { h[0] = (uint8_t)(major << 5 | 26); for (int i = 0; i < 4; i++) h[1 + i] = (uint8_t)(v >> (24 - 8 * i)); n = 5; }
    put(b, h, n);
}

static void text(buf_t *b, const char *s) { size_t n = strlen(s); head(b, 3, n); put(b, s, n); }
static void textn(buf_t *b, const unsigned char *s, size_t n) { head(b, 3, n); put(b, s, n); }

static void num(buf_t *b, double v) {
    /* inteiros exatos viram uint/negint (saída menor e estável); o resto, float64 */
    if (v == (double)(int64_t)v && v > -1e15 && v < 1e15) {
        int64_t i = (int64_t)v;
        if (i >= 0) head(b, 0, (uint64_t)i); else head(b, 1, (uint64_t)(-1 - i));
        return;
    }
    union { double d; uint64_t u; } c = { v };
    uint8_t h[9] = { 0xfb };
    for (int i = 0; i < 8; i++) h[1 + i] = (uint8_t)(c.u >> (56 - 8 * i));
    put(b, h, 9);
}

static void key_num(buf_t *b, const char *k, double v) { text(b, k); num(b, v); }

static int send_error(const char *code, const char *message) {
    buf_t b = { 0 };
    head(&b, 5, 2);
    text(&b, "code"); text(&b, code);
    text(&b, "message"); text(&b, message);
    if (b.oom) { static const char m[] = "OUT_OF_MEMORY"; send_result((const uint8_t *)m, sizeof m - 1); return 1; }
    send_result(b.p, b.len);
    free(b.p);
    return 1;
}

/* ------------------------------------------------------------ entrada CBOR */

typedef struct { const uint8_t *p, *end; int bad; } rd_t;

typedef struct {
    int type; /* 0 nada, 1 número, 2 texto, 3 booleano, 4 nulo */
    double n;
    const char *s; size_t slen;
    int b;
} val_t;

static uint64_t arg(rd_t *r, int info) {
    if (info < 24) return (uint64_t)info;
    int n = info == 24 ? 1 : info == 25 ? 2 : info == 26 ? 4 : info == 27 ? 8 : 0;
    if (!n || r->end - r->p < n) { r->bad = 1; return 0; }
    uint64_t v = 0;
    for (int i = 0; i < n; i++) v = v << 8 | *r->p++;
    return v;
}

static double half(uint16_t h) {
    int e = (h >> 10) & 0x1f, m = h & 0x3ff; double v;
    if (e == 0) v = m * (1.0 / (1 << 24));
    else if (e == 31) v = m ? 0.0 / 0.0 : 1.0 / 0.0;
    else { v = (double)(m + 1024); for (int i = 0; i < e - 25; i++) v *= 2; for (int i = 0; i < 25 - e; i++) v /= 2; }
    return (h & 0x8000) ? -v : v;
}

static val_t value(rd_t *r) {
    val_t v = { 0 };
    if (r->p >= r->end) { r->bad = 1; return v; }
    uint8_t ib = *r->p++; int major = ib >> 5, info = ib & 0x1f;
    switch (major) {
    case 0: v.type = 1; v.n = (double)arg(r, info); break;
    case 1: v.type = 1; v.n = -1.0 - (double)arg(r, info); break;
    case 3: {
        uint64_t n = arg(r, info);
        if ((uint64_t)(r->end - r->p) < n) { r->bad = 1; break; }
        v.type = 2; v.s = (const char *)r->p; v.slen = (size_t)n; r->p += n; break;
    }
    case 7:
        if (info == 20 || info == 21) { v.type = 3; v.b = info == 21; }
        else if (info == 22 || info == 23) v.type = 4;
        else if (info == 25) { v.type = 1; v.n = half((uint16_t)arg(r, info)); }
        else if (info == 26) { union { uint32_t u; float f; } c; c.u = (uint32_t)arg(r, info); v.type = 1; v.n = c.f; }
        else if (info == 27) { union { uint64_t u; double d; } c; c.u = arg(r, info); v.type = 1; v.n = c.d; }
        else r->bad = 1;
        break;
    default: r->bad = 1; /* bytes, arrays, mapas e tags não são opções válidas */
    }
    return v;
}

static int keyeq(const val_t *k, const char *s) { return k->type == 2 && strlen(s) == k->slen && !memcmp(k->s, s, k->slen); }

/* "Code128", "code_128", "CODE-128" → "CODE128" */
static void canon(const char *s, size_t n, char *out, size_t cap) {
    size_t j = 0;
    for (size_t i = 0; i < n && j + 1 < cap; i++) {
        char c = s[i];
        if (c == '_' || c == '-' || c == ' ') continue;
        if (c >= 'a' && c <= 'z') c = (char)(c - 32);
        out[j++] = c;
    }
    out[j] = 0;
}

static int symbology_id(const val_t *v) {
    if (v->type == 1) return (int)v->n;
    if (v->type != 2) return 0;
    char want[40], name[32], got[40];
    canon(v->s, v->slen, want, sizeof want);
    if (!strncmp(want, "BARCODE", 7) && want[7]) memmove(want, want + 7, strlen(want + 7) + 1);
    for (int id = 1; id < 256; id++) {
        if (ZBarcode_BarcodeName(id, name) != 0) continue;
        canon(name + 8 /* "BARCODE_" */, strlen(name + 8), got, sizeof got);
        if (!strcmp(got, want)) return id;
    }
    return 0;
}

/* --------------------------------------------------------------- exportação */

static const char *ink(int colour) {
    static const char *names[] = { "foreground", "cyan", "blue", "magenta", "red", "yellow", "green", "black", "white" };
    return colour >= 1 && colour <= 8 ? names[colour] : names[0];
}

static const char *error_code(int rc) {
    switch (rc) {
    case ZINT_ERROR_TOO_LONG: return "TOO_LONG";
    case ZINT_ERROR_INVALID_DATA: return "INVALID_CHAR";
    case ZINT_ERROR_INVALID_CHECK: return "INVALID_CHECK_DIGIT";
    case ZINT_ERROR_INVALID_OPTION: return "INVALID_OPTION";
    default: return "ENCODER_ERROR";
    }
}

__attribute__((export_name("encode")))
int encode(int lo, int ld) {
    uint8_t *args = malloc((size_t)lo + (size_t)ld + 1);
    if (!args) return send_error("OUT_OF_MEMORY", "sem memória para os argumentos");
    write_args(args);

    struct zint_symbol *sym = ZBarcode_Create();
    if (!sym) { free(args); return send_error("OUT_OF_MEMORY", "ZBarcode_Create falhou"); }
    sym->scale = 0.5f;      /* 1 unidade = 1 módulo */
    sym->input_mode = UNICODE_MODE;
    int extra_mode = 0, have_symbology = 0;
    char msg[200];

    rd_t r = { args, args + lo, 0 };
    uint8_t ib = r.p < r.end ? *r.p++ : 0;
    if ((ib >> 5) != 5) r.bad = 1;
    uint64_t pairs = r.bad ? 0 : arg(&r, ib & 0x1f);
    for (uint64_t i = 0; i < pairs && !r.bad; i++) {
        val_t k = value(&r), v = value(&r);
        if (r.bad) break;
        if (v.type == 4) continue; /* nulo = padrão */
        int on = v.type == 3 ? v.b : v.type == 1 ? v.n != 0 : 0;
        if (keyeq(&k, "symbology")) { sym->symbology = symbology_id(&v); have_symbology = 1; }
        else if (keyeq(&k, "height") && v.type == 1) sym->height = (float)v.n;
        else if (keyeq(&k, "scale") && v.type == 1) sym->scale = (float)v.n;
        else if (keyeq(&k, "whitespace-width") && v.type == 1) sym->whitespace_width = (int)v.n;
        else if (keyeq(&k, "whitespace-height") && v.type == 1) sym->whitespace_height = (int)v.n;
        else if (keyeq(&k, "border-width") && v.type == 1) sym->border_width = (int)v.n;
        else if (keyeq(&k, "option-1") && v.type == 1) sym->option_1 = (int)v.n;
        else if (keyeq(&k, "option-2") && v.type == 1) sym->option_2 = (int)v.n;
        else if (keyeq(&k, "option-3") && v.type == 1) sym->option_3 = (int)v.n;
        else if (keyeq(&k, "show-hrt")) sym->show_hrt = on;
        else if (keyeq(&k, "eci") && v.type == 1) sym->eci = (int)v.n;
        else if (keyeq(&k, "dot-size") && v.type == 1) sym->dot_size = (float)v.n;
        else if (keyeq(&k, "text-gap") && v.type == 1) sym->text_gap = (float)v.n;
        else if (keyeq(&k, "guard-descent") && v.type == 1) sym->guard_descent = (float)v.n;
        else if (keyeq(&k, "gs1-parens")) { if (on) extra_mode |= GS1PARENS_MODE; }
        else if (keyeq(&k, "escape")) { if (on) extra_mode |= ESCAPE_MODE; }
        else if (keyeq(&k, "quiet-zones")) { if (on) sym->output_options |= BARCODE_QUIET_ZONES; }
        else if (keyeq(&k, "no-quiet-zones")) { if (on) sym->output_options |= BARCODE_NO_QUIET_ZONES; }
        else if (keyeq(&k, "dotty")) { if (on) sym->output_options |= BARCODE_DOTTY_MODE; }
        else if (keyeq(&k, "bind")) { if (on) sym->output_options |= BARCODE_BIND; }
        else if (keyeq(&k, "bind-top")) { if (on) sym->output_options |= BARCODE_BIND_TOP; }
        else if (keyeq(&k, "box")) { if (on) sym->output_options |= BARCODE_BOX; }
        else if (keyeq(&k, "primary") && v.type == 2) {
            size_t n = v.slen < sizeof sym->primary - 1 ? v.slen : sizeof sym->primary - 1;
            memcpy(sym->primary, v.s, n); sym->primary[n] = 0;
        } else if (keyeq(&k, "input-mode")) {
            if (v.type == 1) sym->input_mode = (int)v.n;
            else if (keyeq(&v, "data")) sym->input_mode = DATA_MODE;
            else if (keyeq(&v, "unicode")) sym->input_mode = UNICODE_MODE;
            else if (keyeq(&v, "gs1")) sym->input_mode = GS1_MODE;
            else { r.bad = 2; break; }
        } else {
            /* opção desconhecida: erro explícito, nunca ignorada em silêncio */
            size_t n = k.type == 2 && k.slen < 60 ? k.slen : 0;
            memcpy(msg, "opção desconhecida ou de tipo inválido: ", 41);
            memcpy(msg + 41, k.s ? k.s : "", n); msg[41 + n] = 0;
            ZBarcode_Delete(sym); free(args);
            return send_error("INVALID_OPTION", msg);
        }
    }
    if (r.bad) { ZBarcode_Delete(sym); free(args); return send_error("INVALID_OPTION", "opções: CBOR inválido (esperado um mapa de valores simples)"); }
    if (!have_symbology || !sym->symbology) { ZBarcode_Delete(sym); free(args); return send_error("UNSUPPORTED", "simbologia ausente ou desconhecida pelo Zint"); }
    sym->input_mode |= extra_mode;

    int rc = ZBarcode_Encode_and_Buffer_Vector(sym, args + lo, ld, 0);
    free(args);
    if (rc >= ZINT_ERROR) {
        int e = send_error(error_code(rc), sym->errtxt);
        ZBarcode_Delete(sym);
        return e;
    }

    struct zint_vector *vec = sym->vector;
    buf_t b = { 0 };
    size_t nr = 0, nh = 0, nc = 0, ns = 0;
    for (struct zint_vector_rect *x = vec->rectangles; x; x = x->next) nr++;
    for (struct zint_vector_hexagon *x = vec->hexagons; x; x = x->next) nh++;
    for (struct zint_vector_circle *x = vec->circles; x; x = x->next) nc++;
    for (struct zint_vector_string *x = vec->strings; x; x = x->next) ns++;

    head(&b, 5, rc ? 7 : 6);
    key_num(&b, "width", vec->width);
    key_num(&b, "height", vec->height);
    text(&b, "rectangles"); head(&b, 4, nr);
    for (struct zint_vector_rect *x = vec->rectangles; x; x = x->next) {
        head(&b, 5, 5);
        key_num(&b, "x", x->x); key_num(&b, "y", x->y);
        key_num(&b, "width", x->width); key_num(&b, "height", x->height);
        text(&b, "ink"); text(&b, ink(x->colour));
    }
    text(&b, "hexagons"); head(&b, 4, nh);
    for (struct zint_vector_hexagon *x = vec->hexagons; x; x = x->next) {
        head(&b, 5, 4);
        key_num(&b, "x", x->x); key_num(&b, "y", x->y);
        key_num(&b, "diameter", x->diameter); key_num(&b, "rotation", x->rotation);
    }
    text(&b, "circles"); head(&b, 4, nc);
    for (struct zint_vector_circle *x = vec->circles; x; x = x->next) {
        head(&b, 5, 4);
        key_num(&b, "x", x->x); key_num(&b, "y", x->y);
        key_num(&b, "diameter", x->diameter); key_num(&b, "width", x->width);
    }
    text(&b, "strings"); head(&b, 4, ns);
    for (struct zint_vector_string *x = vec->strings; x; x = x->next) {
        head(&b, 5, 7);
        key_num(&b, "x", x->x); key_num(&b, "y", x->y);
        key_num(&b, "fsize", x->fsize); key_num(&b, "width", x->width);
        key_num(&b, "halign", x->halign); key_num(&b, "rotation", x->rotation);
        text(&b, "text"); textn(&b, x->text, (size_t)x->length);
    }
    if (rc) { text(&b, "warning"); text(&b, sym->errtxt); }
    ZBarcode_Delete(sym);
    if (b.oom) { free(b.p); return send_error("OUT_OF_MEMORY", "sem memória para o resultado"); }
    send_result(b.p, b.len);
    free(b.p);
    return 0;
}
