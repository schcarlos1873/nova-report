//! Sandbox: extensões maliciosas ou com defeito viram erro estruturado (RNF-BC-SEG-*, RF-BC-EXT-07).

use std::time::{Duration, Instant};

use nova_domain::barcode::EncodeErrorCode;
use nova_extensions::sandbox::CallOutcome;
use nova_extensions::{SandboxLimits, WasmEncoder};

const IMPORTS: &str = r#"
  (import "typst_env" "wasm_minimal_protocol_write_args_to_buffer" (func $write_args (param i32)))
  (import "typst_env" "wasm_minimal_protocol_send_result_to_host" (func $send (param i32 i32)))"#;

fn module(body: &str) -> Vec<u8> {
    wat::parse_str(format!("(module {IMPORTS}\n{body})")).unwrap()
}

fn small() -> SandboxLimits {
    SandboxLimits { fuel: 5_000_000, memory_bytes: 2 * 1024 * 1024 }
}

#[test]
fn echo_round_trip_and_fresh_instance_per_call() {
    // devolve os argumentos concatenados; um contador global prova que não há estado entre chamadas
    let wasm = module(
        r#"(memory (export "memory") 1)
           (global $calls (mut i32) (i32.const 0))
           (func (export "encode") (param i32 i32) (result i32)
             (global.set $calls (i32.add (global.get $calls) (i32.const 1)))
             (call $write_args (i32.const 16))
             (i32.store8 (i32.const 15) (i32.add (i32.const 48) (global.get $calls)))
             (call $send (i32.const 15) (i32.add (i32.const 1) (i32.add (local.get 0) (local.get 1))))
             (i32.const 0))"#,
    );
    let enc = WasmEncoder::compile(&wasm, "encode").unwrap();
    assert_eq!(enc.arity(), 2);
    for _ in 0..3 {
        let out = enc.call(&[b"ab", b"cd"], small()).unwrap();
        assert_eq!(out, CallOutcome::Ok(b"1abcd".to_vec()));
    }
}

#[test]
fn infinite_loop_hits_fuel_limit() {
    let wasm = module(
        r#"(memory (export "memory") 1)
           (func (export "encode") (param i32 i32) (result i32) (loop $l (br $l)) (i32.const 0))"#,
    );
    let enc = WasmEncoder::compile(&wasm, "encode").unwrap();
    let t = Instant::now();
    let e = enc.call(&[b"", b""], small()).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::Timeout, "{e}");
    assert!(e.message.contains("tempo esgotado"));
    assert!(t.elapsed() < Duration::from_secs(5), "o limite deve cortar rápido: {:?}", t.elapsed());
}

#[test]
fn memory_growth_beyond_limit_traps() {
    let wasm = module(
        r#"(memory (export "memory") 1)
           (func (export "encode") (param i32 i32) (result i32)
             (loop $l (drop (memory.grow (i32.const 16))) (br $l))
             (i32.const 0))"#,
    );
    let enc = WasmEncoder::compile(&wasm, "encode").unwrap();
    let e = enc.call(&[b"", b""], small()).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::OutOfMemory, "{e}");
}

#[test]
fn initial_memory_above_limit_is_refused() {
    // 64 páginas = 4 MiB > 2 MiB do limite
    let wasm = module(
        r#"(memory (export "memory") 64)
           (func (export "encode") (param i32 i32) (result i32) (i32.const 0))"#,
    );
    let enc = WasmEncoder::compile(&wasm, "encode").unwrap();
    let e = enc.call(&[b"", b""], small()).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::OutOfMemory, "{e}");
}

#[test]
fn forbidden_imports_are_denied_at_compile_time() {
    let wasm = wat::parse_str(
        r#"(module
             (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
             (import "typst_env" "wasm_minimal_protocol_send_result_to_host" (func (param i32 i32)))
             (memory (export "memory") 1)
             (func (export "encode") (param i32 i32) (result i32) (i32.const 0)))"#,
    )
    .unwrap();
    let e = WasmEncoder::compile(&wasm, "encode").unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::ImportDenied);
    assert!(e.message.contains("wasi_snapshot_preview1.fd_write"), "{e}");

    // nome permitido com assinatura errada também é recusado
    let wasm = wat::parse_str(
        r#"(module
             (import "typst_env" "wasm_minimal_protocol_write_args_to_buffer" (func (param i64)))
             (memory (export "memory") 1)
             (func (export "encode") (result i32) (i32.const 0)))"#,
    )
    .unwrap();
    assert_eq!(WasmEncoder::compile(&wasm, "encode").unwrap_err().code, EncodeErrorCode::ImportDenied);
}

#[test]
fn structural_problems_are_bad_output() {
    let cases = [
        ("sem memória", r#"(func (export "encode") (param i32 i32) (result i32) (i32.const 0))"#, "encode"),
        ("export ausente", r#"(memory (export "memory") 1)"#, "encode"),
        ("assinatura errada", r#"(memory (export "memory") 1) (func (export "encode") (param f64))"#, "encode"),
    ];
    for (name, body, export) in cases {
        let e = WasmEncoder::compile(&module(body), export).unwrap_err();
        assert_eq!(e.code, EncodeErrorCode::BadOutput, "{name}: {e}");
    }
    assert_eq!(WasmEncoder::compile(b"\0asm lixo", "encode").unwrap_err().code, EncodeErrorCode::BadOutput);

    // retorna sem chamar send_result_to_host
    let enc = WasmEncoder::compile(
        &module(r#"(memory (export "memory") 1) (func (export "encode") (param i32 i32) (result i32) (i32.const 0))"#),
        "encode",
    )
    .unwrap();
    assert_eq!(enc.call(&[b"", b""], small()).unwrap_err().code, EncodeErrorCode::BadOutput);
    // número de argumentos errado
    assert_eq!(enc.call(&[b""], small()).unwrap_err().code, EncodeErrorCode::BadOutput);
}

#[test]
fn guest_trap_is_encoder_error() {
    let wasm = module(r#"(memory (export "memory") 1) (func (export "encode") (param i32 i32) (result i32) unreachable)"#);
    let e = WasmEncoder::compile(&wasm, "encode").unwrap().call(&[b"", b""], small()).unwrap_err();
    assert_eq!(e.code, EncodeErrorCode::EncoderError, "{e}");
}

#[test]
fn out_of_bounds_result_is_reported() {
    let wasm = module(
        r#"(memory (export "memory") 1)
           (func (export "encode") (param i32 i32) (result i32) (call $send (i32.const 65000) (i32.const 1000)) (i32.const 0))"#,
    );
    let e = WasmEncoder::compile(&wasm, "encode").unwrap().call(&[b"", b""], small()).unwrap_err();
    assert!(e.message.contains("fora da memória"), "{e}");
}
