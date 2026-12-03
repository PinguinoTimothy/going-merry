//! Comandos IPC. Cada comando delega en el núcleo y devuelve su resultado.

pub mod ajustes;
pub mod biblioteca;
pub mod catalogo;
pub mod descargas;

use launcher_core::PingResponse;

/// Comando de comprobación. Lo invoca la UI al arrancar.
#[tauri::command]
pub fn ping() -> PingResponse {
    tracing::debug!("comando ping invocado");
    launcher_core::ping()
}
