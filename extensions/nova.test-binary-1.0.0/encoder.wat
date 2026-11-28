;; nova.test-binary: codificador de TESTE da ABI v1 (wasm-minimal-protocol do Typst).
;;
;; NÃO é uma simbologia real. Desenha cada bit dos dados (MSB primeiro) como um
;; módulo: bit 1 = barra de 1 x 10 unidades, bit 0 = espaço. Serve para exercitar
;; descoberta, integridade, sandbox e decodificação do plot sem depender do Zint.
;;
;; Entrada: encode(len_opcoes, len_dados). As opções (CBOR) são ignoradas.
;; Saída (CBOR): {width, height, rectangles: [{x, y, width, height, ink}], hexagons: [], circles: [], strings: []}
;; Erro (código 1): {code: "TOO_LONG", message} quando os dados passam de 32 bytes.
;;
;; O encoder.wasm ao lado é gerado deste arquivo; o teste
;; crates/nova-extensions/tests/test_extension.rs confere que os dois batem
;; (NOVA_REGEN_TEST_EXTENSION=1 regenera).
(module
  (import "typst_env" "wasm_minimal_protocol_write_args_to_buffer" (func $write_args (param i32)))
  (import "typst_env" "wasm_minimal_protocol_send_result_to_host" (func $send (param i32 i32)))
  (memory (export "memory") 1)
  (global $out (mut i32) (i32.const 0))

  ;; constantes CBOR (chaves e cabeçalhos), offset 0..1023
  (data (i32.const 0) "\a6\65\77\69\64\74\68") ;; HDR
  (data (i32.const 8) "\66\68\65\69\67\68\74") ;; H
  (data (i32.const 16) "\6a\72\65\63\74\61\6e\67\6c\65\73") ;; R
  (data (i32.const 32) "\68\68\65\78\61\67\6f\6e\73\80\67\63\69\72\63\6c\65\73\80\67\73\74\72\69\6e\67\73\80") ;; TAIL
  (data (i32.const 64) "\a5\61\78") ;; RECT
  (data (i32.const 72) "\61\79") ;; Y
  (data (i32.const 80) "\65\77\69\64\74\68") ;; W
  (data (i32.const 88) "\66\68\65\69\67\68\74") ;; HT
  (data (i32.const 96) "\63\69\6e\6b\6a\66\6f\72\65\67\72\6f\75\6e\64") ;; INK
  (data (i32.const 112) "\a2\64\63\6f\64\65\68\54\4f\4f\5f\4c\4f\4e\47\67\6d\65\73\73\61\67\65\78\30\6f\20\63\6f\64\69\66\69\63\61\64\6f\72\20\64\65\20\74\65\73\74\65\20\61\63\65\69\74\61\20\6e\6f\20\6d\61\78\69\6d\6f\20\33\32\20\62\79\74\65\73") ;; ERR

  (func $emit (param $src i32) (param $len i32)
    (memory.copy (global.get $out) (local.get $src) (local.get $len))
    (global.set $out (i32.add (global.get $out) (local.get $len))))

  (func $byte (param $b i32)
    (i32.store8 (global.get $out) (local.get $b))
    (global.set $out (i32.add (global.get $out) (i32.const 1))))

  ;; float64 em big-endian, precedido do cabeçalho CBOR 0xfb
  (func $f64 (param $v f64) (local $bits i64) (local $k i32)
    (call $byte (i32.const 0xfb))
    (local.set $bits (i64.reinterpret_f64 (local.get $v)))
    (local.set $k (i32.const 0))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $k) (i32.const 8)))
        (call $byte (i32.wrap_i64
          (i64.shr_u (local.get $bits) (i64.extend_i32_u (i32.sub (i32.const 56) (i32.mul (local.get $k) (i32.const 8)))))))
        (local.set $k (i32.add (local.get $k) (i32.const 1)))
        (br $next))))

  (func (export "encode") (param $lo i32) (param $ld i32) (result i32)
    (local $data i32) (local $count i32) (local $i i32) (local $bits i32)
    (call $write_args (i32.const 1024))
    (local.set $data (i32.add (i32.const 1024) (local.get $lo)))
    (if (i32.gt_u (local.get $ld) (i32.const 32))
      (then (call $send (i32.const 112) (i32.const 73)) (return (i32.const 1))))

    ;; total de barras (bits 1)
    (local.set $i (i32.const 0))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $ld)))
        (local.set $count (i32.add (local.get $count)
          (i32.popcnt (i32.load8_u (i32.add (local.get $data) (local.get $i))))))
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))

    (global.set $out (i32.const 4096))
    (call $emit (i32.const 0) (i32.const 7))                      ;; {"width":
    (call $f64 (f64.convert_i32_u (i32.mul (local.get $ld) (i32.const 8))))
    (call $emit (i32.const 8) (i32.const 7))                      ;; "height":
    (call $f64 (f64.const 10))
    (call $emit (i32.const 16) (i32.const 11))                    ;; "rectangles": [
    (if (i32.lt_u (local.get $count) (i32.const 24))
      (then (call $byte (i32.add (i32.const 0x80) (local.get $count))))
      (else (call $byte (i32.const 0x99))
            (call $byte (i32.shr_u (local.get $count) (i32.const 8)))
            (call $byte (i32.and (local.get $count) (i32.const 0xff)))))

    (local.set $bits (i32.mul (local.get $ld) (i32.const 8)))
    (local.set $i (i32.const 0))
    (block $done
      (loop $next
        (br_if $done (i32.ge_u (local.get $i) (local.get $bits)))
        (if (i32.and
              (i32.shr_u
                (i32.load8_u (i32.add (local.get $data) (i32.shr_u (local.get $i) (i32.const 3))))
                (i32.sub (i32.const 7) (i32.and (local.get $i) (i32.const 7))))
              (i32.const 1))
          (then
            (call $emit (i32.const 64) (i32.const 3))  (call $f64 (f64.convert_i32_u (local.get $i)))  ;; {"x":
            (call $emit (i32.const 72) (i32.const 2))  (call $f64 (f64.const 0))                         ;; "y":
            (call $emit (i32.const 80) (i32.const 6))  (call $f64 (f64.const 1))                         ;; "width":
            (call $emit (i32.const 88) (i32.const 7))  (call $f64 (f64.const 10))                        ;; "height":
            (call $emit (i32.const 96) (i32.const 15))))                                                 ;; "ink":"foreground"}
        (local.set $i (i32.add (local.get $i) (i32.const 1)))
        (br $next)))

    (call $emit (i32.const 32) (i32.const 28))                    ;; hexagons, circles, strings vazios
    (call $send (i32.const 4096) (i32.sub (global.get $out) (i32.const 4096)))
    (i32.const 0))
)
