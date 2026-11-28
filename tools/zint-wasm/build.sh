#!/usr/bin/env bash
# Compila a libzint (versão fixada) + glue.c para WASM, sem WASI importado, e grava a
# extensão embutida `nova.barcode-zint` (D-08, D-16). Uso: tools/zint-wasm/build.sh
#
# Requisitos (macOS): clang com alvo wasm32 (Xcode CLT) e
#   brew install wasi-libc wasi-runtimes lld
# Variáveis opcionais: WASI_SYSROOT, WASI_BUILTINS, WASM_LD, CC.
set -euo pipefail

ZINT_VERSION=2.16.0
ZINT_SHA256=e1077fd5846bdd0128fef3ab8c3c28e93e450d2efaf1424d0aa96e0c9e514591
ZINT_URL="https://github.com/zint/zint/archive/refs/tags/${ZINT_VERSION}.tar.gz"

HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
OUT="$ROOT/crates/nova-extensions/builtin/nova.barcode-zint"
CACHE="$HERE/.cache"
BREW="$(brew --prefix 2>/dev/null || echo /opt/homebrew)"
WASI_SYSROOT="${WASI_SYSROOT:-$BREW/share/wasi-sysroot}"
WASI_BUILTINS="${WASI_BUILTINS:-$(ls "$BREW"/Cellar/wasi-runtimes/*/share/wasi-runtimes/lib/wasm32-unknown-wasip1/libclang_rt.builtins.a 2>/dev/null | tail -1)}"
WASM_LD="${WASM_LD:-$(command -v wasm-ld || echo "$BREW/opt/lld/bin/wasm-ld")}"
CC="${CC:-clang}"

[ -f "$WASI_SYSROOT/lib/wasm32-wasip1/libc.a" ] || { echo "wasi-libc não encontrada em $WASI_SYSROOT"; exit 1; }
[ -f "$WASI_BUILTINS" ] || { echo "libclang_rt.builtins (wasi-runtimes) não encontrada"; exit 1; }

mkdir -p "$CACHE"
TARBALL="$CACHE/zint-$ZINT_VERSION.tar.gz"
[ -f "$TARBALL" ] || curl -sSfL -o "$TARBALL" "$ZINT_URL"
echo "$ZINT_SHA256  $TARBALL" | shasum -a 256 -c - >/dev/null || { echo "sha256 do Zint não confere"; exit 1; }
SRC="$CACHE/zint-$ZINT_VERSION"
[ -d "$SRC" ] || tar xzf "$TARBALL" -C "$CACHE"
BACKEND="$SRC/backend"

# Só codificação e saída vetorial. Os formatos de arquivo (PNG, SVG, EMF...) ficam de
# fora: não são usados e puxariam funções de arquivo da libc (imports WASI).
SOURCES="common.c eci.c general_field.c gs1.c large.c library.c reedsol.c
  2of5.c 2of5inter.c 2of5inter_based.c bc412.c channel.c codabar.c code.c code11.c code128.c
  code128_based.c dxfilmedge.c medical.c plessey.c rss.c telepen.c upcean.c
  auspost.c imail.c mailmark.c postal.c
  aztec.c codablock.c code1.c code16k.c code49.c composite.c dmatrix.c dotcode.c gridmtx.c
  hanxin.c maxicode.c pdf417.c qr.c ultra.c
  vector.c output.c"

OBJ="$CACHE/obj"
rm -rf "$OBJ" && mkdir -p "$OBJ"
CFLAGS="--target=wasm32-wasip1 --sysroot=$WASI_SYSROOT -O2 -ffunction-sections -fdata-sections
  -fno-ident -ffile-prefix-map=$CACHE=. -ffile-prefix-map=$HERE=. -DZINT_NO_PNG -DNDEBUG -w"
for f in $SOURCES; do
  $CC $CFLAGS -I"$BACKEND" -c "$BACKEND/$f" -o "$OBJ/${f%.c}.o"
done
$CC $CFLAGS -I"$BACKEND" -Wall -Wextra -c "$HERE/glue.c" -o "$OBJ/glue.o"
$CC $CFLAGS -I"$BACKEND" -c "$HERE/stubs.c" -o "$OBJ/stubs.o"

mkdir -p "$OUT"
"$WASM_LD" "$OBJ"/*.o "$WASI_SYSROOT/lib/wasm32-wasip1/libc.a" "$WASI_BUILTINS" \
  --no-entry --export=encode --gc-sections --strip-all \
  -z stack-size=1048576 --initial-memory=4194304 \
  -o "$OUT/encoder.wasm"

INTEGRITY="sha256-$(openssl dgst -sha256 -binary "$OUT/encoder.wasm" | base64)"
echo "encoder.wasm: $(wc -c < "$OUT/encoder.wasm") bytes"
echo "integrity:    $INTEGRITY"
echo "Atualize \"integrity\" em $OUT/extension.json (o teste builtin_zint confere)."
