//! Execução de codificadores WASM em sandbox (D-02, RNF-BC-SEG-01..05).
//!
//! * Protocolo: `wasm-minimal-protocol` do Typst. O módulo só pode importar
//!   `typst_env.wasm_minimal_protocol_write_args_to_buffer(ptr)` e
//!   `typst_env.wasm_minimal_protocol_send_result_to_host(ptr, len)`: sem WASI,
//!   rede, arquivos ou relógio.
//! * Limites por chamada: combustível (*fuel*) e teto de memória (`StoreLimits`).
//! * Uma instância nova por chamada: nenhum estado sobrevive entre chamadas.

use nova_domain::barcode::{EncodeError, EncodeErrorCode};
use wasmi::{
    Caller, Config, Engine, ExternType, Linker, Module, Store, StoreLimits, StoreLimitsBuilder, TrapCode, Val, ValType,
};

const ENV: &str = "typst_env";
const WRITE_ARGS: &str = "wasm_minimal_protocol_write_args_to_buffer";
const SEND_RESULT: &str = "wasm_minimal_protocol_send_result_to_host";

/// Limites de execução por chamada. Configuráveis; os padrões valem para todos os hosts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SandboxLimits {
    /// Combustível do wasmi (≈ instruções executadas).
    pub fuel: u64,
    /// Teto de memória linear por instância, em bytes.
    pub memory_bytes: usize,
}

impl Default for SandboxLimits {
    /// 64 MiB (RNF-BC-SEG-03) e 1,2·10¹⁰ de combustível: ≥ 10× o maior caso válido medido
    /// na fase 5 (QR versão 40-L com 4.000 caracteres ≈ 1,03·10⁹; teste
    /// `zint::default_fuel_has_tenfold_headroom`).
    fn default() -> Self {
        Self { fuel: 12_000_000_000, memory_bytes: 64 * 1024 * 1024 }
    }
}

/// Módulo compilado e verificado, pronto para ser instanciado a cada chamada.
pub struct WasmEncoder {
    engine: Engine,
    module: Module,
    linker: Linker<HostState>,
    export: String,
    arity: usize,
}

struct HostState {
    args: Vec<u8>,
    output: Option<Vec<u8>>,
    limits: StoreLimits,
}

/// Resultado de uma chamada: sucesso (código 0) ou erro devolvido pela extensão.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallOutcome {
    Ok(Vec<u8>),
    GuestError { code: i32, payload: Vec<u8> },
}

impl std::fmt::Debug for WasmEncoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WasmEncoder").field("export", &self.export).field("arity", &self.arity).finish()
    }
}

impl WasmEncoder {
    /// Compila e confere imports e exports. Não executa nenhum código da extensão.
    pub fn compile(bytes: &[u8], export: &str) -> Result<Self, EncodeError> {
        let mut config = Config::default();
        config.consume_fuel(true);
        // mesma configuração determinística do plugin do Typst
        config.wasm_relaxed_simd(false);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes)
            .map_err(|e| EncodeError::new(EncodeErrorCode::BadOutput, format!("WASM inválido: {e}")))?;

        let mut denied = Vec::new();
        for import in module.imports() {
            let allowed = import.module() == ENV
                && match (import.name(), import.ty()) {
                    (WRITE_ARGS, ExternType::Func(f)) => f.params() == [ValType::I32] && f.results().is_empty(),
                    (SEND_RESULT, ExternType::Func(f)) => {
                        f.params() == [ValType::I32, ValType::I32] && f.results().is_empty()
                    }
                    _ => false,
                };
            if !allowed {
                denied.push(format!("{}.{}", import.module(), import.name()));
            }
        }
        if !denied.is_empty() {
            return Err(EncodeError::new(
                EncodeErrorCode::ImportDenied,
                format!("importações não permitidas: {} (só `{ENV}.{WRITE_ARGS}` e `{ENV}.{SEND_RESULT}`)", denied.join(", ")),
            ));
        }
        if !matches!(module.get_export("memory"), Some(ExternType::Memory(_))) {
            return Err(EncodeError::new(EncodeErrorCode::BadOutput, "o módulo não exporta `memory`"));
        }
        let arity = match module.get_export(export) {
            Some(ExternType::Func(f)) if f.params().iter().all(|p| *p == ValType::I32) && f.results() == [ValType::I32] => {
                f.params().len()
            }
            Some(_) => {
                return Err(EncodeError::new(
                    EncodeErrorCode::BadOutput,
                    format!("`{export}` deve ser uma função (i32, …) -> i32"),
                ));
            }
            None => return Err(EncodeError::new(EncodeErrorCode::BadOutput, format!("o módulo não exporta `{export}`"))),
        };

        let mut linker = Linker::<HostState>::new(&engine);
        linker
            .func_wrap(ENV, WRITE_ARGS, |mut caller: Caller<'_, HostState>, ptr: u32| -> Result<(), wasmi::Error> {
                let memory = memory(&caller)?;
                let args = std::mem::take(&mut caller.data_mut().args);
                let r = memory.write(&mut caller, ptr as usize, &args);
                caller.data_mut().args = args;
                r.map_err(|_| wasmi::Error::new("write_args_to_buffer: ponteiro fora da memória"))
            })
            .expect("assinatura fixa");
        linker
            .func_wrap(
                ENV,
                SEND_RESULT,
                |mut caller: Caller<'_, HostState>, ptr: u32, len: u32| -> Result<(), wasmi::Error> {
                    let memory = memory(&caller)?;
                    let mut buf = vec![0; len as usize];
                    memory
                        .read(&caller, ptr as usize, &mut buf)
                        .map_err(|_| wasmi::Error::new("send_result_to_host: faixa fora da memória"))?;
                    caller.data_mut().output = Some(buf);
                    Ok(())
                },
            )
            .expect("assinatura fixa");

        Ok(Self { engine, module, linker, export: export.to_string(), arity })
    }

    /// Número de argumentos (blocos de bytes) que a função exportada espera.
    pub fn arity(&self) -> usize {
        self.arity
    }

    /// Instancia e chama a função exportada com `args` (um bloco de bytes por parâmetro).
    pub fn call(&self, args: &[&[u8]], limits: SandboxLimits) -> Result<CallOutcome, EncodeError> {
        if args.len() != self.arity {
            return Err(EncodeError::new(
                EncodeErrorCode::BadOutput,
                format!("`{}` espera {} argumento(s), recebeu {}", self.export, self.arity, args.len()),
            ));
        }
        let state = HostState {
            args: args.concat(),
            output: None,
            limits: StoreLimitsBuilder::new().memory_size(limits.memory_bytes).trap_on_grow_failure(true).build(),
        };
        let mut store = Store::new(&self.engine, state);
        store.limiter(|s| &mut s.limits);
        store.set_fuel(limits.fuel).map_err(|e| host_error(&e))?;

        let instance = self.linker.instantiate_and_start(&mut store, &self.module).map_err(|e| host_error(&e))?;
        let func = instance
            .get_func(&store, &self.export)
            .ok_or_else(|| EncodeError::new(EncodeErrorCode::BadOutput, format!("`{}` não encontrado", self.export)))?;
        let params: Vec<Val> = args.iter().map(|a| Val::I32(a.len() as i32)).collect();
        let mut results = [Val::I32(0)];
        func.call(&mut store, &params, &mut results).map_err(|e| host_error(&e))?;
        let code = results[0].i32().unwrap_or(-1);
        let payload = store.into_data().output.ok_or_else(|| {
            EncodeError::new(EncodeErrorCode::BadOutput, "a extensão não enviou resultado (send_result_to_host)")
        })?;
        Ok(if code == 0 { CallOutcome::Ok(payload) } else { CallOutcome::GuestError { code, payload } })
    }
}

fn memory(caller: &Caller<'_, HostState>) -> Result<wasmi::Memory, wasmi::Error> {
    caller
        .get_export("memory")
        .and_then(|e| e.into_memory())
        .ok_or_else(|| wasmi::Error::new("o módulo não exporta `memory`"))
}

/// Traduz erros do runtime para os códigos da ABI.
fn host_error(e: &wasmi::Error) -> EncodeError {
    let text = e.to_string();
    let code = match e.as_trap_code() {
        Some(TrapCode::OutOfFuel) => EncodeErrorCode::Timeout,
        Some(TrapCode::GrowthOperationLimited) => EncodeErrorCode::OutOfMemory,
        _ if text.contains("fuel") => EncodeErrorCode::Timeout,
        // memória inicial acima do teto: recusada pelo `StoreLimits` na instanciação
        _ if text.contains("limit") || text.contains("memory") && text.contains("grow") => EncodeErrorCode::OutOfMemory,
        _ => EncodeErrorCode::EncoderError,
    };
    let message = match code {
        EncodeErrorCode::Timeout => format!("tempo esgotado: a extensão excedeu o limite de processamento ({text})"),
        EncodeErrorCode::OutOfMemory => format!("memória esgotada: a extensão excedeu o limite de memória ({text})"),
        _ => format!("falha na extensão: {text}"),
    };
    EncodeError::new(code, message)
}
