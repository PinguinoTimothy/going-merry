//! Comandos IPC de descargas. Traducen las órdenes de la interfaz al gestor del núcleo.
//! Las reglas (autorización, límites, estados) las decide `launcher_core`.
//! Los cambios de estado llegan a la interfaz con el evento `descargas-cambio`.

use std::sync::Arc;

use launcher_core::catalog::Catalogo;
use launcher_core::downloads::cola::{Descarga, Estado};
use launcher_core::downloads::gestor::{
    bloquear, ejecutar, ErrorGestor, Evento, Gestor, Notificador,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::state::EstadoApp;

/// Nombre del evento con el que se notifican los cambios de una descarga.
pub const EVENTO_CAMBIO: &str = "descargas-cambio";

const MENSAJE_CATALOGO: &str = "el estado del catálogo no está disponible";

/// Vista de una descarga para la interfaz. Los estados usan los mismos nombres que la interfaz.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DescargaVista {
    pub id: u64,
    pub slug: String,
    pub title: String,
    pub state: &'static str,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub bytes_per_second: u64,
    pub install_dir: String,
    pub error_message: Option<String>,
}

fn nombre_estado(estado: Estado) -> &'static str {
    match estado {
        Estado::EnCola => "queued",
        Estado::Descargando => "running",
        Estado::Pausada => "paused",
        Estado::Descargada => "downloaded",
        Estado::Instalada => "installed",
        Estado::Fallida => "failed",
        Estado::Cancelada => "cancelled",
    }
}

impl DescargaVista {
    pub(crate) fn desde(descarga: &Descarga, catalogo: &Catalogo, velocidad: u64) -> Self {
        let juego = catalogo
            .indice()
            .and_then(|indice| indice.games.iter().find(|g| g.slug == descarga.slug));
        let title = juego
            .map(|g| g.title.clone())
            .unwrap_or_else(|| descarga.slug.clone());
        let total = descarga
            .bytes_totales
            .or(juego.map(|g| g.size_bytes))
            .unwrap_or(0);
        let install_dir = descarga
            .parcial
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default();

        Self {
            id: descarga.id,
            slug: descarga.slug.clone(),
            title,
            state: nombre_estado(descarga.estado),
            bytes_done: descarga.bytes_hechos,
            bytes_total: total,
            bytes_per_second: velocidad,
            install_dir,
            error_message: descarga.error.clone(),
        }
    }
}

/// Ejecuta una orden sobre el gestor con el catálogo bloqueado en el mismo orden
/// que el resto de la aplicación (catálogo antes que gestor).
fn ejecutar_orden<T>(
    estado: &EstadoApp,
    orden: impl FnOnce(&Catalogo, &mut Gestor) -> Result<T, ErrorGestor>,
) -> Result<T, String> {
    let resultado = {
        let catalogo = estado
            .catalogo
            .lock()
            .map_err(|_| MENSAJE_CATALOGO.to_owned())?;
        let mut gestor = bloquear(&estado.descargas);
        orden(&catalogo, &mut gestor).map_err(|e| e.to_string())
    };
    persistir(estado);
    resultado
}

/// Guarda la cola en la base de datos. Un fallo se registra y no interrumpe la orden:
/// la cola sigue en memoria y se volverá a guardar con el siguiente cambio.
pub fn persistir(estado: &EstadoApp) {
    let gestor = bloquear(&estado.descargas);
    let mut guardia = match estado.almacen.lock() {
        Ok(guardia) => guardia,
        Err(_) => {
            tracing::error!("no se pudo bloquear el almacén de descargas");
            return;
        }
    };
    let Some(almacen) = guardia.as_mut() else {
        return;
    };
    if let Err(error) = gestor.persistir(almacen) {
        tracing::error!(error = %error, "no se pudo guardar la cola de descargas");
    }
}

/// Lista todas las descargas de la sesión.
#[tauri::command]
pub fn descargas_listar(estado: State<'_, EstadoApp>) -> Result<Vec<DescargaVista>, String> {
    let catalogo = estado
        .catalogo
        .lock()
        .map_err(|_| MENSAJE_CATALOGO.to_owned())?;
    let gestor = bloquear(&estado.descargas);
    Ok(gestor
        .descargas()
        .iter()
        .map(|d| DescargaVista::desde(d, &catalogo, 0))
        .collect())
}

/// Encola la descarga de un juego y la arranca si hay un hueco libre.
#[tauri::command]
pub fn descargas_encolar(
    slug: String,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<u64, String> {
    let id = ejecutar_orden(&estado, |catalogo, gestor| gestor.encolar(catalogo, &slug))?;
    arrancar_pendientes(&app);
    Ok(id)
}

#[tauri::command]
pub fn descargas_pausar(
    id: u64,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<(), String> {
    ejecutar_orden(&estado, |_, gestor| gestor.pausar(id))?;
    arrancar_pendientes(&app);
    Ok(())
}

#[tauri::command]
pub fn descargas_reanudar(
    id: u64,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<(), String> {
    ejecutar_orden(&estado, |catalogo, gestor| gestor.reanudar(catalogo, id))?;
    arrancar_pendientes(&app);
    Ok(())
}

#[tauri::command]
pub fn descargas_cancelar(
    id: u64,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<(), String> {
    ejecutar_orden(&estado, |_, gestor| gestor.cancelar(id))?;
    arrancar_pendientes(&app);
    Ok(())
}

#[tauri::command]
pub fn descargas_reintentar(
    id: u64,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<(), String> {
    ejecutar_orden(&estado, |catalogo, gestor| gestor.reintentar(catalogo, id))?;
    arrancar_pendientes(&app);
    Ok(())
}

/// Arranca las descargas en cola que caben en el límite de simultáneas. Cada una
/// corre en su propia tarea y, al terminar, vuelve a intentar colocar las pendientes.
pub fn arrancar_pendientes(app: &AppHandle) {
    let estado = app.state::<EstadoApp>();
    let (arranques, iniciales) = {
        let catalogo = match estado.catalogo.lock() {
            Ok(c) => c,
            Err(_) => {
                tracing::error!("no se pudo bloquear el catálogo para arrancar descargas");
                return;
            }
        };
        let mut gestor = bloquear(&estado.descargas);
        let arranques = gestor.arrancables(&catalogo);
        let iniciales: Vec<DescargaVista> = arranques
            .iter()
            .filter_map(|a| gestor.instantanea(a.id))
            .map(|d| DescargaVista::desde(&d, &catalogo, 0))
            .collect();
        (arranques, iniciales)
    };

    persistir(&estado);
    for vista in iniciales {
        emitir(app, vista);
    }

    let gestor = Arc::clone(&estado.descargas);
    let notificador: Notificador = {
        let app = app.clone();
        Arc::new(move |evento: Evento| {
            let estado = app.state::<EstadoApp>();
            let vista = match estado.catalogo.lock() {
                Ok(catalogo) => {
                    DescargaVista::desde(&evento.descarga, &catalogo, evento.velocidad_bytes_s)
                }
                Err(_) => return,
            };
            emitir(&app, vista);
        })
    };

    for arranque in arranques {
        let gestor = Arc::clone(&gestor);
        let notificador = Arc::clone(&notificador);
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            ejecutar(gestor, arranque, notificador).await;
            persistir(&app.state::<EstadoApp>());
            arrancar_pendientes(&app);
        });
    }
}

pub(crate) fn emitir(app: &AppHandle, vista: DescargaVista) {
    if let Err(error) = app.emit(EVENTO_CAMBIO, vista) {
        tracing::warn!(error = %error, "no se pudo notificar un cambio de descarga");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_estado_del_nucleo_tiene_el_nombre_que_usa_la_interfaz() {
        assert_eq!(nombre_estado(Estado::EnCola), "queued");
        assert_eq!(nombre_estado(Estado::Descargando), "running");
        assert_eq!(nombre_estado(Estado::Pausada), "paused");
        assert_eq!(nombre_estado(Estado::Descargada), "downloaded");
        assert_eq!(nombre_estado(Estado::Instalada), "installed");
        assert_eq!(nombre_estado(Estado::Fallida), "failed");
        assert_eq!(nombre_estado(Estado::Cancelada), "cancelled");
    }
}
