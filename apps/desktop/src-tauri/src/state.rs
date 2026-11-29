use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use tokio::sync::Notify;

use nova_application::{ConnectionService, DocumentService, RenderService};
use nova_extensions::SharedRegistry;

/// Serviços de aplicação compartilhados entre os comandos IPC.
pub struct AppState {
    pub documents: DocumentService,
    pub render: RenderService,
    pub connections: ConnectionService,
    /// Impressão digital das fontes adicionais carregadas (ver `commands::fonts_fingerprint`).
    pub font_fingerprint: Mutex<String>,
    /// Extensões carregadas, compartilhadas com render e validação (recarregáveis sem reiniciar).
    pub extensions: Arc<SharedRegistry>,
    /// Pasta do `.nrep` usada na última carga (contribui `extensions/` do projeto).
    pub extension_project: Mutex<Option<PathBuf>>,
    /// Avisos da carga de extensões e fontes (painel de Extensões).
    pub extension_warnings: RwLock<Vec<String>>,
    /// Testes de conexão em andamento (id da requisição → sinal de cancelamento).
    pub pending_tests: Mutex<HashMap<String, Arc<Notify>>>,
}
