//! Comandos IPC de ajustes. Traducen la carpeta de instalación al núcleo.
//! La comprobación de escritura y la regla de carpeta efectiva están en `launcher_core`.

use std::path::PathBuf;

use launcher_core::downloads::carpeta::{carpeta_efectiva, carpeta_por_defecto, comprobar_carpeta};
use launcher_core::downloads::gestor::bloquear;
use serde::Serialize;
use tauri::State;

use crate::state::EstadoApp;

const MENSAJE_ALMACEN: &str =
    "la base de datos de descargas no está disponible; no se puede guardar el ajuste";

/// Ajustes de instalación para la interfaz.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AjustesVista {
    /// Carpeta que se usará al instalar: la elegida o la de por defecto.
    pub carpeta_instalacion: Option<String>,
    /// `true` si el usuario ha elegido una carpeta. `false` significa que se usa la de por defecto.
    pub carpeta_elegida: bool,
}

/// Carpeta por defecto según `%LOCALAPPDATA%` del sistema.
pub(crate) fn carpeta_por_defecto_del_sistema() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    carpeta_por_defecto(base.as_deref())
}

fn vista(elegida: Option<PathBuf>) -> AjustesVista {
    let carpeta_elegida = elegida.is_some();
    let efectiva = carpeta_efectiva(elegida, carpeta_por_defecto_del_sistema());
    AjustesVista {
        carpeta_instalacion: efectiva.map(|ruta| ruta.display().to_string()),
        carpeta_elegida,
    }
}

/// Devuelve los ajustes de instalación actuales.
#[tauri::command]
pub fn ajustes_obtener(estado: State<'_, EstadoApp>) -> Result<AjustesVista, String> {
    let almacen = estado.almacen.lock().unwrap_or_else(|e| e.into_inner());
    let elegida = match almacen.as_ref() {
        Some(almacen) => almacen.carpeta_instalacion().map_err(|e| e.to_string())?,
        None => None,
    };
    Ok(vista(elegida))
}

/// Cambia la carpeta de instalación. Antes la crea si falta y comprueba que se puede
/// escribir en ella. Si la comprobación falla, no guarda nada.
#[tauri::command]
pub fn ajustes_cambiar_carpeta_instalacion(
    estado: State<'_, EstadoApp>,
    ruta: String,
) -> Result<AjustesVista, String> {
    let ruta = PathBuf::from(ruta);
    comprobar_carpeta(&ruta).map_err(|e| e.to_string())?;

    // Orden de bloqueo: descargas antes que almacén (ver `state.rs`).
    let mut gestor = bloquear(&estado.descargas);
    let mut almacen = estado.almacen.lock().unwrap_or_else(|e| e.into_inner());
    let almacen = almacen.as_mut().ok_or_else(|| MENSAJE_ALMACEN.to_owned())?;
    almacen
        .guardar_carpeta_instalacion(&ruta)
        .map_err(|e| e.to_string())?;
    gestor.establecer_carpeta_instalacion(Some(ruta.clone()));

    Ok(vista(Some(ruta)))
}
