//! Ports (contratos) do domínio. Implementações vivem na infraestrutura
//! (`nova-connectors`, adaptadores do app desktop) e são injetadas na composição.

use std::path::Path;

use crate::DomainResult;
use crate::barcode::{BarcodePlot, EncodeError, EncodeRequest, SymbologyDescriptor};
use crate::connection::ConnectionProfile;
use crate::report::ReportDefinition;

/// Armazenamento seguro de segredos (Keychain, Credential Manager, Secret Service...).
pub trait CredentialVault: Send + Sync {
    fn store(&self, alias: &str, secret: &str) -> DomainResult<()>;
    fn get(&self, alias: &str) -> DomainResult<Option<String>>;
    fn delete(&self, alias: &str) -> DomainResult<()>;
}

/// Persistência dos perfis de conexão (metadados sem segredos).
pub trait ConnectionProfileRepository: Send + Sync {
    fn list(&self) -> DomainResult<Vec<ConnectionProfile>>;
    fn get(&self, alias: &str) -> DomainResult<Option<ConnectionProfile>>;
    fn save(&self, profile: ConnectionProfile) -> DomainResult<()>;
    fn delete(&self, alias: &str) -> DomainResult<()>;
}

/// Persistência de definições `.nrep`.
pub trait ReportRepository: Send + Sync {
    fn load(&self, path: &Path) -> DomainResult<ReportDefinition>;
    fn save(&self, path: &Path, report: &ReportDefinition) -> DomainResult<()>;
}

/// Codificador de códigos de barras (SRS §5.3). Implementado pelo adaptador
/// `nova-extensions` (WASM em sandbox). Fica no domínio, e não na aplicação,
/// porque a engine (camada abaixo da aplicação) precisa codificar durante o layout.
pub trait BarcodeEncoder: Send + Sync {
    /// Simbologias das extensões ativas.
    fn symbologies(&self) -> Vec<SymbologyDescriptor>;
    /// Codifica um símbolo. Nunca entra em pânico: falhas viram [`EncodeError`].
    fn encode(&self, request: &EncodeRequest) -> Result<BarcodePlot, EncodeError>;
}
