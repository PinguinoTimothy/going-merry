//! Modelo del índice del catálogo y validación estructural.
//!
//! Los nombres de los campos forman parte del contrato del formato. Por eso
//! se usan identificadores en inglés y las restricciones se validan aquí,
//! antes de aceptar un índice. Cualquier campo desconocido se rechaza.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// Única versión del formato que este núcleo sabe leer.
pub const FORMATO_ACTUAL: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub format: u32,
    /// Número de secuencia creciente. Impide aplicar índices antiguos (rollback).
    pub sequence: u64,
    pub signed_at: String,
    pub sources: Vec<Source>,
    pub games: Vec<Game>,
    pub authorizations: Vec<Authorization>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Estado {
    Active,
    Revoked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocolo {
    Http,
    Torrent,
}

/// Fuente autorizada de distribución. Solo puede servir desde sus dominios declarados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub protocols: Vec<Protocolo>,
    pub allowed_domains: Vec<String>,
    pub status: Estado,
    pub agreement_ref: String,
    pub revoked_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plataforma {
    Windows,
    Linux,
    Macos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodigoLicencia {
    Freeware,
    OpenSource,
    OwnTitle,
    PublisherAgreement,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Requisitos {
    pub minimum: String,
    pub recommended: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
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
    pub artifacts: Vec<Artifact>,
}

/// Archivo descargable de un juego, servido por una fuente concreta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    pub source_id: String,
    pub platform: Plataforma,
    pub file_name: String,
    pub size_bytes: u64,
    /// SHA-256 del archivo final. Es la comprobación de integridad.
    pub sha256: String,
    pub download_url: Option<String>,
    pub torrent: Option<InfoTorrent>,
}

/// Datos del `.torrent` publicado por la fuente. Solo se usan los trackers declarados.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InfoTorrent {
    /// SHA-256 del fichero `.torrent`, para verificarlo antes de usarlo.
    pub file_sha256: String,
    /// Infohash SHA-1 en hexadecimal (40 caracteres).
    pub infohash: String,
    pub trackers: Vec<String>,
}

/// Registro de autorización de distribución de un juego por una fuente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Authorization {
    pub game_slug: String,
    pub source_id: String,
    pub status: Estado,
    pub evidence_url: String,
    pub evidence_hash: String,
    pub granted_at: String,
    pub revoked_reason: Option<String>,
}

/// Errores de validación estructural. Un índice con cualquiera de estos se rechaza entero.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorIndice {
    #[error("versión de formato {0} no soportada (se espera {FORMATO_ACTUAL})")]
    FormatoNoSoportado(u32),
    #[error("la secuencia debe ser mayor que cero")]
    SecuenciaCero,
    #[error("identificador duplicado: {0}")]
    Duplicado(String),
    #[error("referencia a un elemento inexistente: {0}")]
    ReferenciaDesconocida(String),
    #[error("la fuente '{0}' no tiene dominios permitidos")]
    FuenteSinDominios(String),
    #[error("la evidencia de la autorización '{0}' debe ser una URL https")]
    EvidenciaNoHttps(String),
    #[error("hash mal formado en '{0}'")]
    HashInvalido(String),
    #[error("el archivo '{0}' no tiene origen de descarga")]
    ArchivoSinOrigen(String),
    #[error("el archivo '{0}' no tiene autorización para su fuente")]
    ArchivoSinAutorizacion(String),
    #[error("la fuente no permite el protocolo {0:?}")]
    ProtocoloNoPermitido(Protocolo),
    #[error("URL no permitida: {0}")]
    UrlNoPermitida(String),
    #[error("infohash mal formado en '{0}'")]
    InfohashInvalido(String),
    #[error("el archivo '{0}' declara torrent pero no tiene trackers")]
    TorrentSinTrackers(String),
    #[error("el JSON del índice no es válido")]
    JsonInvalido,
}

/// Comprueba la forma del índice y sus referencias internas.
pub fn validar(index: &Index) -> Result<(), ErrorIndice> {
    if index.format != FORMATO_ACTUAL {
        return Err(ErrorIndice::FormatoNoSoportado(index.format));
    }
    if index.sequence == 0 {
        return Err(ErrorIndice::SecuenciaCero);
    }

    let mut fuentes: HashMap<&str, &Source> = HashMap::new();
    for fuente in &index.sources {
        if fuentes.insert(fuente.id.as_str(), fuente).is_some() {
            return Err(ErrorIndice::Duplicado(format!("fuente {}", fuente.id)));
        }
        if fuente.allowed_domains.is_empty() {
            return Err(ErrorIndice::FuenteSinDominios(fuente.id.clone()));
        }
    }

    let mut juegos: HashSet<&str> = HashSet::new();
    for juego in &index.games {
        if !juegos.insert(juego.slug.as_str()) {
            return Err(ErrorIndice::Duplicado(format!("juego {}", juego.slug)));
        }
    }

    let mut autorizaciones: HashSet<(&str, &str)> = HashSet::new();
    for auth in &index.authorizations {
        let clave = format!("{}/{}", auth.game_slug, auth.source_id);
        if !juegos.contains(auth.game_slug.as_str())
            || !fuentes.contains_key(auth.source_id.as_str())
        {
            return Err(ErrorIndice::ReferenciaDesconocida(clave));
        }
        if !autorizaciones.insert((auth.game_slug.as_str(), auth.source_id.as_str())) {
            return Err(ErrorIndice::Duplicado(format!("autorización {clave}")));
        }
        if !auth.evidence_url.starts_with("https://") {
            return Err(ErrorIndice::EvidenciaNoHttps(clave));
        }
        if !es_sha256(&auth.evidence_hash) {
            return Err(ErrorIndice::HashInvalido(clave));
        }
    }

    for juego in &index.games {
        for archivo in &juego.artifacts {
            let nombre = format!("{}/{}", juego.slug, archivo.file_name);
            let fuente = fuentes
                .get(archivo.source_id.as_str())
                .ok_or_else(|| ErrorIndice::ReferenciaDesconocida(nombre.clone()))?;

            if !autorizaciones.contains(&(juego.slug.as_str(), archivo.source_id.as_str())) {
                return Err(ErrorIndice::ArchivoSinAutorizacion(nombre));
            }
            if !es_sha256(&archivo.sha256) {
                return Err(ErrorIndice::HashInvalido(nombre));
            }
            if archivo.download_url.is_none() && archivo.torrent.is_none() {
                return Err(ErrorIndice::ArchivoSinOrigen(nombre));
            }

            if let Some(url) = &archivo.download_url {
                if !fuente.protocols.contains(&Protocolo::Http) {
                    return Err(ErrorIndice::ProtocoloNoPermitido(Protocolo::Http));
                }
                comprobar_url(url, &["https"], fuente)?;
            }

            if let Some(torrent) = &archivo.torrent {
                if !fuente.protocols.contains(&Protocolo::Torrent) {
                    return Err(ErrorIndice::ProtocoloNoPermitido(Protocolo::Torrent));
                }
                if !es_sha256(&torrent.file_sha256) {
                    return Err(ErrorIndice::HashInvalido(nombre));
                }
                if !es_infohash(&torrent.infohash) {
                    return Err(ErrorIndice::InfohashInvalido(nombre));
                }
                if torrent.trackers.is_empty() {
                    return Err(ErrorIndice::TorrentSinTrackers(nombre));
                }
                for tracker in &torrent.trackers {
                    comprobar_url(tracker, &["https", "udp"], fuente)?;
                }
            }
        }
    }

    Ok(())
}

/// Comprueba que una URL usa un esquema permitido y un host de la lista de la fuente.
fn comprobar_url(texto: &str, esquemas: &[&str], fuente: &Source) -> Result<(), ErrorIndice> {
    let no_permitida = || ErrorIndice::UrlNoPermitida(texto.to_owned());
    let url = Url::parse(texto).map_err(|_| no_permitida())?;
    if !esquemas.contains(&url.scheme()) {
        return Err(no_permitida());
    }
    let host = url
        .host_str()
        .ok_or_else(no_permitida)?
        .to_ascii_lowercase();
    if !fuente
        .allowed_domains
        .iter()
        .any(|d| d.eq_ignore_ascii_case(&host))
    {
        return Err(no_permitida());
    }
    Ok(())
}

fn es_sha256(texto: &str) -> bool {
    texto.len() == 64
        && texto
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn es_infohash(texto: &str) -> bool {
    texto.len() == 40
        && texto
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Analiza el payload ya verificado. Valida la forma antes de devolverlo.
pub fn analizar(payload: &[u8]) -> Result<Index, ErrorIndice> {
    let index: Index = serde_json::from_slice(payload).map_err(|_| ErrorIndice::JsonInvalido)?;
    validar(&index)?;
    Ok(index)
}
