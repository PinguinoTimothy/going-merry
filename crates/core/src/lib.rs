//! Núcleo del launcher.
//!
//! Este crate no depende de Tauri. Contiene la lógica de negocio: firma y
//! verificación del índice, validación, autorizaciones y aplicación de
//! revocaciones. Todo se puede probar sin interfaz gráfica.

pub mod authorization;
pub mod catalog;
pub mod downloads;
pub mod index;
pub mod signing;

use serde::Serialize;

/// Respuesta del comando de comprobación de salud del núcleo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PingResponse {
    pub message: String,
    pub core_version: String,
}

/// Comprueba que el núcleo responde y devuelve su versión.
pub fn ping() -> PingResponse {
    PingResponse {
        message: "pong".to_owned(),
        core_version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_responde_pong() {
        let r = ping();
        assert_eq!(r.message, "pong");
    }

    #[test]
    fn ping_incluye_version_del_nucleo() {
        let r = ping();
        assert_eq!(r.core_version, env!("CARGO_PKG_VERSION"));
    }
}
