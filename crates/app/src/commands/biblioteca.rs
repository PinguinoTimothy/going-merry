//! Comando IPC de la biblioteca. La regla (qué está instalado) la decide `launcher_core`.

use launcher_core::catalog::Catalogo;
use launcher_core::downloads::biblioteca;
use launcher_core::downloads::gestor::bloquear;
use serde::Serialize;
use tauri::State;

use crate::state::EstadoApp;

const MENSAJE_CATALOGO: &str = "el estado del catálogo no está disponible";

/// Juego instalado tal como lo ve la interfaz.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JuegoInstaladoVista {
    pub slug: String,
    pub title: String,
    pub install_path: String,
}

fn titulo_en_catalogo(catalogo: &Catalogo, slug: &str) -> Option<String> {
    catalogo
        .indice()
        .and_then(|indice| indice.games.iter().find(|g| g.slug == slug))
        .map(|g| g.title.clone())
}

/// Lista los juegos instalados en este equipo.
#[tauri::command]
pub fn biblioteca_listar(estado: State<'_, EstadoApp>) -> Result<Vec<JuegoInstaladoVista>, String> {
    // Mismo orden de bloqueo que el resto de la aplicación: catálogo antes que gestor.
    let catalogo = estado
        .catalogo
        .lock()
        .map_err(|_| MENSAJE_CATALOGO.to_owned())?;
    let gestor = bloquear(&estado.descargas);

    let juegos =
        biblioteca::juegos_instalados(gestor.descargas(), gestor.carpeta_instalacion(), |slug| {
            titulo_en_catalogo(&catalogo, slug)
        });
    Ok(juegos
        .into_iter()
        .map(|juego| JuegoInstaladoVista {
            slug: juego.slug,
            title: juego.titulo,
            install_path: juego.ruta.display().to_string(),
        })
        .collect())
}
