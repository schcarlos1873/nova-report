//! Integridade `sha256-<base64>` (formato SRI), conferida antes de instanciar (RNF-BC-SEG-04).

use base64::Engine as _;
use sha2::{Digest, Sha256};

/// Calcula o valor de `integrity` de um conteúdo.
pub fn compute(bytes: &[u8]) -> String {
    format!("sha256-{}", base64::engine::general_purpose::STANDARD.encode(Sha256::digest(bytes)))
}

/// Extrai o digest de 32 bytes de um valor `sha256-<base64>`.
pub fn parse(value: &str) -> Option<[u8; 32]> {
    let b = crate::manifest::b64(value.strip_prefix("sha256-")?)?;
    b.try_into().ok()
}

/// Confere o conteúdo contra o valor declarado.
pub fn verify(bytes: &[u8], declared: &str) -> Result<(), String> {
    let expected = parse(declared).ok_or_else(|| format!("`integrity` inválido: \"{declared}\""))?;
    let actual: [u8; 32] = Sha256::digest(bytes).into();
    if actual == expected {
        Ok(())
    } else {
        Err(format!("integridade inválida: o sha256 do arquivo ({}) não confere com o manifesto ({declared})", compute(bytes)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_input_matches_known_digest() {
        assert_eq!(compute(b""), "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU=");
    }

    #[test]
    fn verify_detects_tampering() {
        let v = compute(b"abc");
        assert!(verify(b"abc", &v).is_ok());
        let e = verify(b"abd", &v).unwrap_err();
        assert!(e.contains("não confere"), "{e}");
        assert!(verify(b"abc", "sha256-curto").is_err());
    }
}
