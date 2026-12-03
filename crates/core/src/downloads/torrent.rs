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
use std::path::Path;
use std::sync::Arc;

use librqbit::api::TorrentIdOrHash;
use librqbit::{
    torrent_from_bytes, AddTorrent, AddTorrentOptions, DhtSessionConfig, ManagedTorrent, Session,
    SessionOptions, TorrentStatsState,
};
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
    #[error("error de la sesión BitTorrent: {0}")]
    Sesion(String),
}

/// Opciones de sesión para el MVP: sin subida, sin trackers globales, sin descubrimiento local.
pub fn opciones_de_sesion() -> SessionOptions {
    SessionOptions {
        disable_upload: true,
        disable_local_service_discovery: true,
        trackers: HashSet::new(),
        // DHT activo sin persistencia: por defecto librqbit guarda su estado en una
        // carpeta del sistema, fuera de la carpeta de datos de la app.
        dht: Some(DhtSessionConfig {
            persistence: None,
            ..DhtSessionConfig::default()
        }),
        ..SessionOptions::default()
    }
}

/// Crea la sesión de librqbit con las reglas del MVP. Sin persistencia propia de
/// librqbit: la reanudación la controla la app (ver `docs/authorizations.md`).
pub async fn crear_sesion(carpeta_salida: &Path) -> Result<Arc<Session>, ErrorTorrent> {
    Session::new_with_opts(carpeta_salida.to_path_buf(), opciones_de_sesion())
        .await
        .map_err(|error| ErrorTorrent::Sesion(error.to_string()))
}

/// Agrega un `.torrent` ya verificado en pausa, con su carpeta de salida. Si la sesión
/// ya lo gestiona, devuelve el mismo manejador. No inicia ninguna transferencia.
pub async fn agregar_pausado(
    sesion: &Arc<Session>,
    torrent: Vec<u8>,
    carpeta_salida: &Path,
) -> Result<Arc<ManagedTorrent>, ErrorTorrent> {
    let salida = carpeta_salida.to_str().ok_or_else(|| {
        ErrorTorrent::Sesion("la carpeta de salida no es texto válido".to_owned())
    })?;
    let opciones = AddTorrentOptions {
        paused: true,
        // Permite reutilizar los archivos parciales de una reanudación.
        overwrite: true,
        output_folder: Some(salida.to_owned()),
        ..AddTorrentOptions::default()
    };
    let respuesta = sesion
        .add_torrent(AddTorrent::from_bytes(torrent), Some(opciones))
        .await
        .map_err(|error| ErrorTorrent::Sesion(error.to_string()))?;
    let manejador = respuesta
        .into_handle()
        .ok_or_else(|| ErrorTorrent::Sesion("la sesión no devolvió el torrent".to_owned()))?;
    esperar_inicializacion(&manejador).await?;
    Ok(manejador)
}

/// Espera a que librqbit termine la comprobación inicial de los datos. Hasta entonces,
/// reanudar no tiene efecto: librqbit ignora la orden si la comprobación sigue en curso.
async fn esperar_inicializacion(torrent: &Arc<ManagedTorrent>) -> Result<(), ErrorTorrent> {
    loop {
        let estado = torrent.stats();
        if let Some(error) = estado.error {
            return Err(ErrorTorrent::Sesion(error));
        }
        if !matches!(estado.state, TorrentStatsState::Initializing { .. }) {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
}

/// Pausa una transferencia. Conserva los datos descargados.
pub async fn pausar(
    sesion: &Arc<Session>,
    torrent: &Arc<ManagedTorrent>,
) -> Result<(), ErrorTorrent> {
    sesion
        .pause(torrent)
        .await
        .map_err(|error| ErrorTorrent::Sesion(error.to_string()))
}

/// Reanuda una transferencia pausada. Quien llama debe haber comprobado la autorización.
pub async fn reanudar(
    sesion: &Arc<Session>,
    torrent: &Arc<ManagedTorrent>,
) -> Result<(), ErrorTorrent> {
    sesion
        .unpause(torrent)
        .await
        .map_err(|error| ErrorTorrent::Sesion(error.to_string()))
}

/// Quita el torrent de la sesión. Con `borrar_archivos`, también borra lo descargado.
pub async fn cancelar(
    sesion: &Arc<Session>,
    torrent: &Arc<ManagedTorrent>,
    borrar_archivos: bool,
) -> Result<(), ErrorTorrent> {
    sesion
        .delete(TorrentIdOrHash::Hash(torrent.info_hash()), borrar_archivos)
        .await
        .map_err(|error| ErrorTorrent::Sesion(error.to_string()))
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
    use std::net::SocketAddr;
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
        assert!(opciones
            .dht
            .as_ref()
            .is_some_and(|dht| dht.persistence.is_none()));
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

    /// Sesión sin DHT ni escucha, para que las pruebas no salgan a Internet.
    async fn sesion_de_prueba(dir: &Path) -> Arc<Session> {
        Session::new_with_opts(
            dir.join("salida"),
            SessionOptions {
                dht: None,
                listen: None,
                ..opciones_de_sesion()
            },
        )
        .await
        .expect("debe crearse la sesión")
    }

    /// Como `agregar_pausado`, pero con pares iniciales. Solo lo usan las pruebas que
    /// necesitan un peer conocido; la producción no conoce pares de antemano.
    async fn agregar_con_pares(
        sesion: &Arc<Session>,
        bytes: Vec<u8>,
        carpeta: &Path,
        pares: Vec<SocketAddr>,
    ) -> Arc<ManagedTorrent> {
        let opciones = AddTorrentOptions {
            paused: true,
            overwrite: true,
            output_folder: Some(carpeta.to_str().unwrap().to_owned()),
            initial_peers: Some(pares),
            ..AddTorrentOptions::default()
        };
        let manejador = sesion
            .add_torrent(AddTorrent::from_bytes(bytes), Some(opciones))
            .await
            .expect("debe agregarse")
            .into_handle()
            .expect("debe quedar gestionado");
        esperar_inicializacion(&manejador)
            .await
            .expect("debe inicializarse");
        manejador
    }

    /// Peer mínimo de prueba: el otro extremo de una conexión BitTorrent. Anuncia todas
    /// las piezas y sirve bloques del contenido `relleno`. No es una sesión de librqbit.
    async fn arrancar_peer(relleno: u8, piezas: usize) -> SocketAddr {
        let escucha = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let direccion = escucha.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((conexion, _)) = escucha.accept().await {
                tokio::spawn(async move {
                    if let Err(error) = servir(conexion, relleno, piezas).await {
                        eprintln!("peer de prueba: conexión cerrada: {error}");
                    }
                });
            }
        });
        direccion
    }

    async fn servir(
        mut conexion: tokio::net::TcpStream,
        relleno: u8,
        piezas: usize,
    ) -> std::io::Result<()> {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let mut saludo = [0u8; 68];
        conexion.read_exact(&mut saludo).await?;
        let mut respuesta = Vec::with_capacity(68);
        respuesta.push(19);
        respuesta.extend_from_slice(b"BitTorrent protocol");
        respuesta.extend_from_slice(&[0u8; 8]);
        respuesta.extend_from_slice(&saludo[28..48]);
        respuesta.extend_from_slice(b"-PRUEBA-000000000000");
        conexion.write_all(&respuesta).await?;

        // Bitfield con todas las piezas: la primera pieza es el bit más significativo.
        let mut campos = vec![0u8; piezas.div_ceil(8)];
        for pieza in 0..piezas {
            campos[pieza / 8] |= 0x80 >> (pieza % 8);
        }
        enviar(&mut conexion, 5, &campos).await?;
        enviar(&mut conexion, 1, &[]).await?; // unchoke

        loop {
            let mut longitud = [0u8; 4];
            conexion.read_exact(&mut longitud).await?;
            let longitud = u32::from_be_bytes(longitud) as usize;
            if longitud == 0 {
                continue; // keep-alive
            }
            let mut mensaje = vec![0u8; longitud];
            conexion.read_exact(&mut mensaje).await?;
            if mensaje[0] == 6 && mensaje.len() == 13 {
                // request: pieza, inicio y tamaño del bloque. Se responde con `relleno`.
                let pieza = &mensaje[1..5];
                let inicio = &mensaje[5..9];
                let tamano = u32::from_be_bytes(mensaje[9..13].try_into().unwrap()) as usize;
                let mut carga = Vec::with_capacity(8 + tamano);
                carga.extend_from_slice(pieza);
                carga.extend_from_slice(inicio);
                carga.extend(std::iter::repeat_n(relleno, tamano));
                enviar(&mut conexion, 7, &carga).await?;
            }
        }
    }

    async fn enviar(
        conexion: &mut tokio::net::TcpStream,
        id: u8,
        carga: &[u8],
    ) -> std::io::Result<()> {
        use tokio::io::AsyncWriteExt;

        let longitud = u32::try_from(carga.len() + 1).unwrap();
        conexion.write_all(&longitud.to_be_bytes()).await?;
        conexion.write_all(&[id]).await?;
        conexion.write_all(carga).await
    }

    #[tokio::test]
    async fn una_descarga_completa_desde_un_peer_sin_subida() {
        let dir = tempfile::tempdir().unwrap();
        let origen = dir.path().join("juego.bin");
        std::fs::write(&origen, vec![7u8; 64 * 1024]).unwrap();
        let resultado = create_torrent(
            &origen,
            CreateTorrentOptions {
                name: Some("juego"),
                trackers: Vec::new(),
                piece_length: None,
            },
            &BlockingSpawner::new(4),
        )
        .await
        .expect("debe crearse el torrent");
        let bytes = resultado.as_bytes().expect("debe serializarse").to_vec();
        let piezas = torrent_from_bytes(&bytes)
            .unwrap()
            .info
            .data
            .pieces
            .as_ref()
            .len()
            / 20;
        let peer = arrancar_peer(7, piezas).await;

        let sesion = sesion_de_prueba(dir.path()).await;
        let salida = dir.path().join("descargado");
        let torrent = agregar_con_pares(&sesion, bytes, &salida, vec![peer]).await;
        reanudar(&sesion, &torrent).await.expect("debe reanudarse");

        let plazo = tokio::time::timeout(std::time::Duration::from_secs(60), async {
            loop {
                let estado = torrent.stats();
                assert!(
                    estado.error.is_none(),
                    "error de la transferencia: {:?}",
                    estado.error
                );
                if estado.finished {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        })
        .await;

        assert!(
            plazo.is_ok(),
            "la descarga no terminó en 60 s: {:?}",
            torrent.stats()
        );
        assert_eq!(
            std::fs::read(salida.join("juego")).unwrap(),
            vec![7u8; 64 * 1024]
        );
        assert_eq!(
            torrent.stats().uploaded_bytes,
            0,
            "la sesión no debe subir nada"
        );
    }

    #[tokio::test]
    async fn agregar_pausado_deja_el_torrent_en_pausa() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, _) = crear_torrent(dir.path()).await;
        let sesion = sesion_de_prueba(dir.path()).await;

        let torrent = agregar_pausado(&sesion, bytes, &dir.path().join("juego"))
            .await
            .expect("debe agregarse");

        assert!(torrent.is_paused());
    }

    #[tokio::test]
    async fn reanudar_y_pausar_cambian_el_estado() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, _) = crear_torrent(dir.path()).await;
        let sesion = sesion_de_prueba(dir.path()).await;
        let torrent = agregar_pausado(&sesion, bytes, &dir.path().join("juego"))
            .await
            .expect("debe agregarse");

        reanudar(&sesion, &torrent).await.expect("debe reanudarse");
        assert!(!torrent.is_paused());

        pausar(&sesion, &torrent).await.expect("debe pausarse");
        assert!(torrent.is_paused());
    }

    #[tokio::test]
    async fn cancelar_quita_el_torrent_de_la_sesion() {
        let dir = tempfile::tempdir().unwrap();
        let (bytes, _) = crear_torrent(dir.path()).await;
        let sesion = sesion_de_prueba(dir.path()).await;
        let torrent = agregar_pausado(&sesion, bytes, &dir.path().join("juego"))
            .await
            .expect("debe agregarse");

        cancelar(&sesion, &torrent, false)
            .await
            .expect("debe cancelarse");

        assert!(sesion
            .get(TorrentIdOrHash::Hash(torrent.info_hash()))
            .is_none());
    }
}
