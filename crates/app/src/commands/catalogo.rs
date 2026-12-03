//! Comandos IPC del catálogo. Traducen las consultas del núcleo a vistas planas.
//! No contienen reglas de negocio: las decide `launcher_core`.

use launcher_core::authorization::{self, EstadoCatalogo};
use launcher_core::catalog::ResultadoAplicacion;
use launcher_core::downloads::gestor::bloquear;
use launcher_core::index::{CodigoLicencia, Estado, Game, Index, Plataforma, Requisitos};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::commands::descargas::{emitir, persistir, DescargaVista};
use crate::state::{claves_de_confianza, EstadoApp};

/// Vista de un juego para la interfaz.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JuegoVista {
    pub slug: String,
    pub title: String,
    pub publisher: String,
    pub version: String,
    pub size_bytes: u64,
    pub release_date: String,
    pub description: String,
    pub genres: Vec<String>,
    pub tags: Vec<String>,
    pub platforms: Vec<Plataforma>,
    pub license: CodigoLicencia,
    pub requirements: Requisitos,
    pub source_name: String,
    pub agreement_ref: String,
    /// true si tiene autorización vigente y aparece en el catálogo.
    pub listed: bool,
    /// Motivo visible cuando el juego no está listado.
    pub reason: Option<String>,
}

fn vista(index: &Index, juego: &Game) -> JuegoVista {
    let listado = authorization::estado_juego(index, &juego.slug) == Some(EstadoCatalogo::Listado);

    let autorizacion_activa = index
        .authorizations
        .iter()
        .find(|a| a.game_slug == juego.slug && a.status == Estado::Active);
    let autorizacion_cualquiera = index
        .authorizations
        .iter()
        .find(|a| a.game_slug == juego.slug);

    let fuente = autorizacion_activa
        .or(autorizacion_cualquiera)
        .and_then(|a| index.sources.iter().find(|s| s.id == a.source_id));

    let reason = if listado {
        None
    } else {
        Some(
            autorizacion_cualquiera
                .and_then(|a| a.revoked_reason.clone())
                .unwrap_or_else(|| "El juego no tiene autorización vigente.".to_owned()),
        )
    };

    JuegoVista {
        slug: juego.slug.clone(),
        title: juego.title.clone(),
        publisher: juego.publisher.clone(),
        version: juego.version.clone(),
        size_bytes: juego.size_bytes,
        release_date: juego.release_date.clone(),
        description: juego.description.clone(),
        genres: juego.genres.clone(),
        tags: juego.tags.clone(),
        platforms: juego.platforms.clone(),
        license: juego.license,
        requirements: juego.requirements.clone(),
        source_name: fuente.map(|f| f.name.clone()).unwrap_or_default(),
        agreement_ref: fuente.map(|f| f.agreement_ref.clone()).unwrap_or_default(),
        listed: listado,
        reason,
    }
}

fn bloqueo_error() -> String {
    "el estado del catálogo no está disponible".to_owned()
}

/// Juegos visibles en el catálogo.
#[tauri::command]
pub fn catalogo_listar(estado: State<'_, EstadoApp>) -> Result<Vec<JuegoVista>, String> {
    let catalogo = estado.catalogo.lock().map_err(|_| bloqueo_error())?;
    let Some(index) = catalogo.indice() else {
        return Ok(Vec::new());
    };
    Ok(index
        .games
        .iter()
        .filter(|g| authorization::estado_juego(index, &g.slug) == Some(EstadoCatalogo::Listado))
        .map(|g| vista(index, g))
        .collect())
}

/// Un juego concreto, incluidos los retirados (para mostrar su aviso).
#[tauri::command]
pub fn catalogo_obtener(
    slug: String,
    estado: State<'_, EstadoApp>,
) -> Result<Option<JuegoVista>, String> {
    let catalogo = estado.catalogo.lock().map_err(|_| bloqueo_error())?;
    let Some(index) = catalogo.indice() else {
        return Ok(None);
    };
    Ok(index
        .games
        .iter()
        .find(|g| g.slug == slug)
        .map(|g| vista(index, g)))
}

/// Aplica un sobre firmado. Lo usará el actualizador; hoy solo se invoca desde pruebas.
#[tauri::command]
pub fn catalogo_aplicar(
    sobre: String,
    app: AppHandle,
    estado: State<'_, EstadoApp>,
) -> Result<String, String> {
    // Orden de bloqueo: catálogo, luego gestor. La cola se persiste fuera de estos bloqueos.
    let (resultado, vistas) = {
        let mut catalogo = estado.catalogo.lock().map_err(|_| bloqueo_error())?;
        let resultado = catalogo
            .aplicar(&sobre, &claves_de_confianza())
            .map_err(|e| e.to_string())?;

        let vistas = if matches!(resultado, ResultadoAplicacion::Aplicado { .. }) {
            let mut gestor = bloquear(&estado.descargas);
            let ids = gestor.revisar_autorizaciones(&catalogo);
            // Variable intermedia: el iterador no debe vivir más que el guardia del gestor.
            let vistas: Vec<DescargaVista> = ids
                .into_iter()
                .filter_map(|id| gestor.instantanea(id))
                .map(|descarga| DescargaVista::desde(&descarga, &catalogo, 0))
                .collect();
            vistas
        } else {
            Vec::new()
        };
        (resultado, vistas)
    };

    if !vistas.is_empty() {
        persistir(&estado);
        for vista in vistas {
            emitir(&app, vista);
        }
    }
    Ok(format!("{resultado:?}"))
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;
    use crate::state::INDICE_DESARROLLO;
    use launcher_core::catalog::Catalogo;

    fn catalogo_de_desarrollo() -> Catalogo {
        let mut catalogo = Catalogo::nuevo();
        catalogo
            .aplicar(INDICE_DESARROLLO, &claves_de_confianza())
            .expect("el índice de desarrollo debe ser válido");
        catalogo
    }

    #[test]
    fn el_listado_excluye_los_juegos_retirados() {
        let catalogo = catalogo_de_desarrollo();
        let index = catalogo.indice().expect("índice aplicado");
        let visibles: Vec<&str> = index
            .games
            .iter()
            .filter(|g| {
                authorization::estado_juego(index, &g.slug) == Some(EstadoCatalogo::Listado)
            })
            .map(|g| g.slug.as_str())
            .collect();
        assert!(!visibles.contains(&"rail-sim-classic"));
        assert!(visibles.contains(&"ember-chess"));
    }

    #[test]
    fn la_vista_de_un_juego_retirado_incluye_el_motivo() {
        let catalogo = catalogo_de_desarrollo();
        let index = catalogo.indice().expect("índice aplicado");
        let juego = index
            .games
            .iter()
            .find(|g| g.slug == "rail-sim-classic")
            .expect("juego presente");
        let v = vista(index, juego);
        assert!(!v.listed);
        assert!(v.reason.as_deref().unwrap_or_default().contains("revocó"));
    }

    #[test]
    fn la_vista_de_un_juego_listado_incluye_la_fuente() {
        let catalogo = catalogo_de_desarrollo();
        let index = catalogo.indice().expect("índice aplicado");
        let juego = index
            .games
            .iter()
            .find(|g| g.slug == "ember-chess")
            .expect("juego presente");
        let v = vista(index, juego);
        assert!(v.listed);
        assert_eq!(v.reason, None);
        assert_eq!(v.source_name, "Servidor de distribución de Brasa Juegos");
        assert_eq!(v.agreement_ref, "ACU-BRASA-2025-07");
    }
}
