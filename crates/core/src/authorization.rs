//! Puerta única de autorización: decide si un juego puede servirse desde una fuente.
//!
//! Toda descarga e instalación debe pasar por aquí. No se decide nada en la
//! interfaz ni en los protocolos de transferencia.

use thiserror::Error;

use crate::index::{Estado, Index};

/// Estado de un juego en el catálogo, derivado de sus autorizaciones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoCatalogo {
    /// Tiene al menos una autorización activa desde una fuente activa.
    Listado,
    /// No tiene ninguna autorización vigente. No se muestra ni se puede instalar.
    Retirado,
}

/// Motivo por el que se deniega el acceso. Los mensajes son para el usuario.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Denegacion {
    #[error("no hay un catálogo cargado")]
    SinIndice,
    #[error("el juego no existe en el catálogo")]
    JuegoDesconocido,
    #[error("el juego ha sido retirado del catálogo")]
    JuegoRetirado,
    #[error("la fuente no existe")]
    FuenteDesconocida,
    #[error("la fuente ha sido revocada")]
    FuenteRevocada,
    #[error("no existe autorización de esta fuente para el juego")]
    SinAutorizacion,
    #[error("la autorización de esta fuente ha sido revocada")]
    AutorizacionRevocada,
    #[error("la fuente no publica archivo para este juego")]
    SinArchivo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Permitida,
    Denegada(Denegacion),
}

/// Estado del juego según sus autorizaciones. `None` si el juego no existe.
pub fn estado_juego(index: &Index, slug: &str) -> Option<EstadoCatalogo> {
    index.games.iter().find(|g| g.slug == slug)?;

    let autorizado = index.authorizations.iter().any(|auth| {
        auth.game_slug == slug
            && auth.status == Estado::Active
            && fuente_activa(index, &auth.source_id)
    });

    Some(if autorizado {
        EstadoCatalogo::Listado
    } else {
        EstadoCatalogo::Retirado
    })
}

/// Decide si `slug` puede servirse desde `source_id`.
pub fn comprobar(index: &Index, slug: &str, source_id: &str) -> Decision {
    let juego = match index.games.iter().find(|g| g.slug == slug) {
        Some(j) => j,
        None => return Decision::Denegada(Denegacion::JuegoDesconocido),
    };

    let fuente = match index.sources.iter().find(|s| s.id == source_id) {
        Some(f) => f,
        None => return Decision::Denegada(Denegacion::FuenteDesconocida),
    };
    if fuente.status == Estado::Revoked {
        return Decision::Denegada(Denegacion::FuenteRevocada);
    }

    let autorizacion = index
        .authorizations
        .iter()
        .find(|a| a.game_slug == slug && a.source_id == source_id);
    match autorizacion {
        None => return Decision::Denegada(Denegacion::SinAutorizacion),
        Some(a) if a.status == Estado::Revoked => {
            return Decision::Denegada(Denegacion::AutorizacionRevocada)
        }
        Some(_) => {}
    }

    if estado_juego(index, slug) == Some(EstadoCatalogo::Retirado) {
        return Decision::Denegada(Denegacion::JuegoRetirado);
    }

    if !juego.artifacts.iter().any(|a| a.source_id == source_id) {
        return Decision::Denegada(Denegacion::SinArchivo);
    }

    Decision::Permitida
}

fn fuente_activa(index: &Index, source_id: &str) -> bool {
    index
        .sources
        .iter()
        .any(|s| s.id == source_id && s.status == Estado::Active)
}
