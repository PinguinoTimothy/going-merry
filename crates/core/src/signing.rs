//! Firma y verificación Ed25519 del índice del catálogo.
//!
//! El índice viaja dentro de un sobre. La firma cubre exactamente los bytes
//! del payload (no un JSON re-serializado), así que no hay ambigüedad de
//! canonicalización. La app solo confía en las claves públicas que tiene
//! embebidas; el sobre indica cuál usar, pero no puede añadir claves.

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Clone, Error, PartialEq, Eq)]
pub enum ErrorFirma {
    #[error("el sobre del índice no tiene un formato válido")]
    SobreMalformado,
    #[error("la clave de firma '{0}' no es de confianza")]
    ClaveDesconocida(String),
    #[error("la codificación base64 del sobre no es válida")]
    CodificacionInvalida,
    #[error("la firma del índice no es válida")]
    FirmaInvalida,
    #[error("la clave pública embebida tiene un formato incorrecto")]
    ClavePublicaInvalida,
}

/// Sobre que transporta el índice firmado.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sobre {
    /// Identificador de la clave que firma. Debe coincidir con una clave de confianza.
    pub key_id: String,
    /// Bytes exactos del índice, en base64.
    pub payload: String,
    /// Firma Ed25519 de los bytes del payload, en base64.
    pub signature: String,
}

/// Clave pública de confianza, embebida en la aplicación.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaveDeConfianza {
    pub key_id: String,
    pub clave_publica: [u8; 32],
}

/// Resultado de verificar un sobre. Los bytes del payload ya están validados por firma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verificado {
    pub payload: Vec<u8>,
    pub payload_sha256: String,
    pub key_id: String,
}

/// Verifica un sobre JSON contra las claves de confianza.
pub fn verificar(sobre_json: &str, claves: &[ClaveDeConfianza]) -> Result<Verificado, ErrorFirma> {
    let sobre: Sobre = serde_json::from_str(sobre_json).map_err(|_| ErrorFirma::SobreMalformado)?;

    let clave = claves
        .iter()
        .find(|c| c.key_id == sobre.key_id)
        .ok_or_else(|| ErrorFirma::ClaveDesconocida(sobre.key_id.clone()))?;

    let payload = BASE64
        .decode(&sobre.payload)
        .map_err(|_| ErrorFirma::CodificacionInvalida)?;
    let firma_bytes = BASE64
        .decode(&sobre.signature)
        .map_err(|_| ErrorFirma::CodificacionInvalida)?;

    let firma = Signature::from_slice(&firma_bytes).map_err(|_| ErrorFirma::FirmaInvalida)?;
    let clave_publica = VerifyingKey::from_bytes(&clave.clave_publica)
        .map_err(|_| ErrorFirma::ClavePublicaInvalida)?;

    clave_publica
        .verify(&payload, &firma)
        .map_err(|_| ErrorFirma::FirmaInvalida)?;

    Ok(Verificado {
        payload_sha256: sha256_hex(&payload),
        payload,
        key_id: sobre.key_id,
    })
}

/// Firma un payload y devuelve el sobre. Lo usa la herramienta de firma, no la app.
pub fn firmar(payload: &[u8], clave: &SigningKey, key_id: &str) -> Sobre {
    let firma = clave.sign(payload);
    Sobre {
        key_id: key_id.to_owned(),
        payload: BASE64.encode(payload),
        signature: BASE64.encode(firma.to_bytes()),
    }
}

/// SHA-256 en hexadecimal minúscula.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
