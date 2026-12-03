//! BitTorrent con librqbit 9.1.0 (versión fijada en `crates/core/Cargo.toml`).
//!
//! Reglas de producto que este módulo aplica (ver `docs/authorizations.md`):
//! - Sin subida: la feature `disable-upload` de librqbit y `disable_upload` activo.
//! - Sin trackers globales: `trackers` vacío. Un `.torrent` solo puede anunciar trackers
//!   que figuren en el índice firmado.
//! - DHT y PEX permitidos. LSD (descubrimiento por multicast en la red local) desactivado,
//!   porque no está entre las decisiones de producto.
//! - Solo se aceptan `.torrent` verificados contra su SHA-256 e infohash publicados.
//!   Los magnet links no se aceptan: sus trackers no se pueden comprobar antes de usarlos.

use std::collections::HashSet;

use librqbit::{torrent_from_bytes, SessionOptions};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::index::InfoTorrent;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorTorrent {
    #[error("el archivo .torrent no coincide con su SHA-256 publicado")]
    HashNoCoincide,
    #[error("el .torrent no es válido: {0}")]
    NoValido(String),
    #[error("el infohash del .torrent no coincide con el publicado")]
    InfohashNoCoincide,
    #[error("el .torrent anuncia un tracker que no figura en el índice: {0}")]
    TrackerNoDeclarado(String),
}

/// Opciones de sesión para el MVP: sin subida, sin trackers globales, sin descubrimiento local.
pub fn opciones_de_sesion() -> SessionOptions {
    SessionOptions {
        disable_upload: true,
        disable_local_service_discovery: true,
        trackers: HashSet::new(),
        ..SessionOptions::default()
    }
}

/// Comprueba un `.torrent` antes de usarlo: su SHA-256, su infohash y que todos sus
/// trackers estén declarados en el índice.
pub fn verificar_torrent(bytes: &[u8], declarado: &InfoTorrent) -> Result<(), ErrorTorrent> {
    if sha256_hex(bytes) != declarado.file_sha256 {
        return Err(ErrorTorrent::HashNoCoincide);
    }
    let meta =
        torrent_from_bytes(bytes).map_err(|error| ErrorTorrent::NoValido(error.to_string()))?;
    if meta.info_hash.as_string() != declarado.infohash {
        return Err(ErrorTorrent::InfohashNoCoincide);
    }

    let permitidos: HashSet<&str> = declarado.trackers.iter().map(String::as_str).collect();
    let anunciados = meta
        .announce
        .iter()
        .chain(meta.announce_list.iter().flatten());
    for tracker in anunciados {
        let url = String::from_utf8_lossy(tracker.0).into_owned();
        if !permitidos.contains(url.as_str()) {
            return Err(ErrorTorrent::TrackerNoDeclarado(url));
        }
    }
    Ok(())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::Path;

    use librqbit::spawn_utils::BlockingSpawner;
    use librqbit::SessionOptions;
    use librqbit::{create_torrent, AddTorrent, AddTorrentOptions, CreateTorrentOptions};

    const TRACKER: &str = "https://tracker.brasa.example/announce";

    /// Crea un `.torrent` real de un archivo de prueba, anunciando `TRACKER`.
    async fn crear_torrent(dir: &Path) -> (Vec<u8>, String) {
        let origen = dir.join("juego.bin");
        std::fs::write(&origen, vec![7u8; 64 * 1024]).unwrap();
        let resultado = create_torrent(
            &origen,
            CreateTorrentOptions {
                name: Some("juego"),
                trackers: vec![TRACKER.to_owned()],
                piece_length: None,
            },
            &BlockingSpawner::new(4),
        )
        .await
        .expect("debe crearse el torrent de prueba");
        let bytes = resultado.as_bytes().expect("debe serializarse").to_vec();
        let infohash = torrent_from_bytes(&bytes).unwrap().info_hash.as_string();
        (bytes, infohash)
    }

    fn declarado(bytes: &[u8], infohash: &str, trackers: &[&str]) -> InfoTorrent {
        InfoTorrent {
            file_sha256: sha256_hex(bytes),
            infohash: infohash.to_owned(),
            trackers: trackers.iter().map(|t| (*t).to_owned()).collect(),
        }
    }

    #[tokio::test]
    async fn un_torrent_publicado_se_acepta() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, infohash) = crear_torrent(dir.path()).await;

        assert_eq!(
            verificar_torrent(&bytes, &declarado(&bytes, &infohash, &[TRACKER])),
            Ok(())
        );
    }

    #[tokio::test]
    async fn un_torrent_alterado_se_rechaza_por_su_hash() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, infohash) = crear_torrent(dir.path()).await;
        let publicado = declarado(&bytes, &infohash, &[TRACKER]);
        let mut alterado = bytes.clone();
        alterado.push(b' ');

        assert_eq!(
            verificar_torrent(&alterado, &publicado),
            Err(ErrorTorrent::HashNoCoincide)
        );
    }

    #[tokio::test]
    async fn un_tracker_no_declarado_se_rechaza() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, infohash) = crear_torrent(dir.path()).await;
        let publicado = declarado(&bytes, &infohash, &["https://otro.example/announce"]);

        assert_eq!(
            verificar_torrent(&bytes, &publicado),
            Err(ErrorTorrent::TrackerNoDeclarado(TRACKER.to_owned()))
        );
    }

    #[tokio::test]
    async fn un_infohash_distinto_se_rechaza() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, _) = crear_torrent(dir.path()).await;
        let publicado = declarado(&bytes, &"0".repeat(40), &[TRACKER]);

        assert_eq!(
            verificar_torrent(&bytes, &publicado),
            Err(ErrorTorrent::InfohashNoCoincide)
        );
    }

    #[test]
    fn las_opciones_no_suben_ni_usan_trackers_globales() {
        let opciones = opciones_de_sesion();

        assert!(opciones.disable_upload);
        assert!(opciones.trackers.is_empty());
        assert!(opciones.disable_local_service_discovery);
    }

    #[tokio::test]
    async fn la_sesion_agrega_el_torrent_solo_con_sus_trackers() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, _) = crear_torrent(dir.path()).await;
        // Sin DHT ni escucha de red: la prueba no debe abrir sockets ni salir a Internet.
        // Requiere sockets IPv6 en el sistema: librqbit 9.1.0 abre siempre [::]:0 para
        // los trackers UDP, y `ipv4_only` no lo evita.
        let sesion = librqbit::Session::new_with_opts(
            dir.path().join("salida"),
            SessionOptions {
                dht: None,
                listen: None,
                ..opciones_de_sesion()
            },
        )
        .await
        .expect("debe crearse la sesión");

        let respuesta = sesion
            .add_torrent(
                AddTorrent::from_bytes(bytes),
                Some(AddTorrentOptions {
                    paused: true,
                    ..Default::default()
                }),
            )
            .await
            .expect("debe agregarse el torrent");
        let handle = respuesta.into_handle().expect("debe quedar gestionado");

        let trackers: HashSet<String> = handle
            .shared()
            .trackers
            .iter()
            .map(|url| url.to_string())
            .collect();
        assert_eq!(trackers, HashSet::from([TRACKER.to_owned()]));
    }
}
