//! Persistencia de la cola de descargas en SQLite.
//!
//! Guarda cada descarga y el siguiente identificador. No guarda el progreso
//! intermedio: al reanudar, el tamaño del archivo parcial indica hasta dónde
//! llegó la descarga. No depende de Tauri.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::downloads::cola::{Descarga, Estado};
use crate::index::Protocolo;

const ESQUEMA: &str = "
CREATE TABLE IF NOT EXISTS descargas (
    id            INTEGER PRIMARY KEY,
    slug          TEXT NOT NULL,
    fuente        TEXT NOT NULL,
    url           TEXT NOT NULL,
    parcial       TEXT NOT NULL,
    bytes_hechos  INTEGER NOT NULL,
    bytes_totales INTEGER,
    etag          TEXT,
    estado        TEXT NOT NULL,
    error         TEXT
);
CREATE TABLE IF NOT EXISTS metadatos (
    clave TEXT PRIMARY KEY,
    valor INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS ajustes (
    clave TEXT PRIMARY KEY,
    valor TEXT NOT NULL
);
";

/// Versión del esquema que escribe esta build. La versión 1 es `ESQUEMA`, sin
/// `user_version`; la 2 añade la tabla de torrents; la 3, el protocolo de cada descarga.
/// Ver `migrar`.
const VERSION_ESQUEMA: i64 = 3;

/// Migración de la versión 1 a la 2. Solo crea tablas nuevas: no toca `descargas`.
const MIGRACION_V2: &str = "
CREATE TABLE IF NOT EXISTS torrents (
    id             INTEGER PRIMARY KEY,
    slug           TEXT NOT NULL,
    fuente         TEXT NOT NULL,
    infohash       TEXT NOT NULL,
    torrent        BLOB NOT NULL,
    carpeta_salida TEXT NOT NULL,
    pausada        INTEGER NOT NULL
);
";

/// Migración de la versión 2 a la 3. Las descargas que ya existen son HTTP.
const MIGRACION_V3: &str =
    "ALTER TABLE descargas ADD COLUMN protocolo TEXT NOT NULL DEFAULT 'http';";

const CLAVE_CARPETA_INSTALACION: &str = "carpeta_instalacion";

#[derive(Debug, Error)]
pub enum ErrorPersistencia {
    #[error("no se pudo acceder a la base de datos de descargas: {0}")]
    BaseDeDatos(#[from] rusqlite::Error),
    #[error("dato de descargas no válido: {0}")]
    DatoNoValido(String),
}

/// Contenido recuperado de la base de datos.
#[derive(Debug)]
pub struct Guardado {
    pub descargas: Vec<Descarga>,
    pub siguiente_id: u64,
}

/// Fila tal como sale de SQLite, antes de convertir los tipos.
struct Fila {
    id: i64,
    slug: String,
    fuente: String,
    url: String,
    parcial: String,
    bytes_hechos: i64,
    bytes_totales: Option<i64>,
    etag: Option<String>,
    estado: String,
    error: Option<String>,
    protocolo: String,
}

/// Torrent verificado, guardado para reanudarlo tras un reinicio.
///
/// `torrent` son los bytes del `.torrent` ya comprobados contra el índice firmado.
/// `id` es el de la descarga en la cola.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorrentGuardado {
    pub id: u64,
    pub slug: String,
    pub fuente: String,
    pub infohash: String,
    pub torrent: Vec<u8>,
    pub carpeta_salida: PathBuf,
    pub pausada: bool,
}

/// Almacén de la cola. Cada guardado sustituye el contenido anterior en una transacción.
pub struct Almacen {
    conexion: Connection,
}

impl Almacen {
    pub fn abrir(ruta: &Path) -> Result<Self, ErrorPersistencia> {
        Self::desde_conexion(Connection::open(ruta)?)
    }

    pub fn en_memoria() -> Result<Self, ErrorPersistencia> {
        Self::desde_conexion(Connection::open_in_memory()?)
    }

    fn desde_conexion(conexion: Connection) -> Result<Self, ErrorPersistencia> {
        conexion.execute_batch(ESQUEMA)?;
        migrar(&conexion)?;
        Ok(Self { conexion })
    }

    /// Sustituye lo guardado por el estado actual en una sola transacción.
    pub fn guardar(
        &mut self,
        descargas: &[Descarga],
        siguiente_id: u64,
    ) -> Result<(), ErrorPersistencia> {
        let transaccion = self.conexion.transaction()?;
        transaccion.execute("DELETE FROM descargas", [])?;
        {
            let mut insertar = transaccion.prepare(
                "INSERT INTO descargas
                    (id, slug, fuente, url, parcial, bytes_hechos, bytes_totales, etag, estado, error, protocolo)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            for descarga in descargas {
                let parcial = ruta_a_texto(&descarga.parcial)?;
                let bytes_totales = descarga.bytes_totales.map(a_i64).transpose()?;
                insertar.execute(params![
                    a_i64(descarga.id)?,
                    &descarga.slug,
                    &descarga.fuente,
                    &descarga.url,
                    parcial,
                    a_i64(descarga.bytes_hechos)?,
                    bytes_totales,
                    &descarga.etag,
                    estado_a_texto(descarga.estado),
                    &descarga.error,
                    protocolo_a_texto(descarga.protocolo),
                ])?;
            }
        }
        transaccion.execute(
            "INSERT INTO metadatos (clave, valor) VALUES ('siguiente_id', ?1)
             ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
            params![a_i64(siguiente_id)?],
        )?;
        transaccion.commit()?;
        Ok(())
    }

    /// Lee la cola guardada. Un dato que no se entiende es un error, no se ignora.
    pub fn cargar(&self) -> Result<Guardado, ErrorPersistencia> {
        let mut sentencia = self.conexion.prepare(
            "SELECT id, slug, fuente, url, parcial, bytes_hechos, bytes_totales, etag, estado, error, protocolo
             FROM descargas ORDER BY id",
        )?;
        let filas = sentencia.query_map([], |f| {
            Ok(Fila {
                id: f.get(0)?,
                slug: f.get(1)?,
                fuente: f.get(2)?,
                url: f.get(3)?,
                parcial: f.get(4)?,
                bytes_hechos: f.get(5)?,
                bytes_totales: f.get(6)?,
                etag: f.get(7)?,
                estado: f.get(8)?,
                error: f.get(9)?,
                protocolo: f.get(10)?,
            })
        })?;

        let mut descargas = Vec::new();
        for fila in filas {
            let fila = fila?;
            descargas.push(Descarga {
                id: a_u64(fila.id)?,
                slug: fila.slug,
                fuente: fila.fuente,
                url: fila.url,
                parcial: PathBuf::from(fila.parcial),
                bytes_hechos: a_u64(fila.bytes_hechos)?,
                bytes_totales: fila.bytes_totales.map(a_u64).transpose()?,
                etag: fila.etag,
                estado: texto_a_estado(&fila.estado)?,
                error: fila.error,
                protocolo: texto_a_protocolo(&fila.protocolo)?,
            });
        }

        let siguiente: Option<i64> = self
            .conexion
            .query_row(
                "SELECT valor FROM metadatos WHERE clave = 'siguiente_id'",
                [],
                |f| f.get(0),
            )
            .optional()?;
        let siguiente_id = match siguiente {
            Some(valor) => a_u64(valor)?,
            None => 1,
        };

        Ok(Guardado {
            descargas,
            siguiente_id,
        })
    }

    /// Guarda la carpeta de instalación elegida. Sustituye la anterior.
    ///
    /// No comprueba que la carpeta sea escribible: eso lo hace
    /// `carpeta::comprobar_carpeta` antes de llamar aquí.
    pub fn guardar_carpeta_instalacion(&mut self, ruta: &Path) -> Result<(), ErrorPersistencia> {
        self.conexion.execute(
            "INSERT INTO ajustes (clave, valor) VALUES (?1, ?2)
             ON CONFLICT(clave) DO UPDATE SET valor = excluded.valor",
            params![CLAVE_CARPETA_INSTALACION, ruta_a_texto(ruta)?],
        )?;
        Ok(())
    }

    /// Carpeta de instalación guardada, si el usuario ha elegido una.
    pub fn carpeta_instalacion(&self) -> Result<Option<PathBuf>, ErrorPersistencia> {
        let valor: Option<String> = self
            .conexion
            .query_row(
                "SELECT valor FROM ajustes WHERE clave = ?1",
                params![CLAVE_CARPETA_INSTALACION],
                |f| f.get(0),
            )
            .optional()?;
        Ok(valor.map(PathBuf::from))
    }

    /// Guarda un torrent verificado. Si ya existe uno con el mismo identificador, lo sustituye.
    pub fn guardar_torrent(&mut self, torrent: &TorrentGuardado) -> Result<(), ErrorPersistencia> {
        self.conexion.execute(
            "INSERT INTO torrents (id, slug, fuente, infohash, torrent, carpeta_salida, pausada)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                slug = excluded.slug,
                fuente = excluded.fuente,
                infohash = excluded.infohash,
                torrent = excluded.torrent,
                carpeta_salida = excluded.carpeta_salida,
                pausada = excluded.pausada",
            params![
                a_i64(torrent.id)?,
                &torrent.slug,
                &torrent.fuente,
                &torrent.infohash,
                &torrent.torrent,
                ruta_a_texto(&torrent.carpeta_salida)?,
                torrent.pausada,
            ],
        )?;
        Ok(())
    }

    /// Torrents guardados, ordenados por identificador.
    pub fn cargar_torrents(&self) -> Result<Vec<TorrentGuardado>, ErrorPersistencia> {
        let mut consulta = self.conexion.prepare(
            "SELECT id, slug, fuente, infohash, torrent, carpeta_salida, pausada
             FROM torrents ORDER BY id",
        )?;
        let filas = consulta
            .query_map([], |f| {
                Ok((
                    f.get::<_, i64>(0)?,
                    f.get::<_, String>(1)?,
                    f.get::<_, String>(2)?,
                    f.get::<_, String>(3)?,
                    f.get::<_, Vec<u8>>(4)?,
                    f.get::<_, String>(5)?,
                    f.get::<_, bool>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        filas
            .into_iter()
            .map(
                |(id, slug, fuente, infohash, torrent, carpeta_salida, pausada)| {
                    Ok(TorrentGuardado {
                        id: a_u64(id)?,
                        slug,
                        fuente,
                        infohash,
                        torrent,
                        carpeta_salida: PathBuf::from(carpeta_salida),
                        pausada,
                    })
                },
            )
            .collect()
    }
}

/// Lleva la base a `VERSION_ESQUEMA`. Una base sin `user_version` (0) tiene el esquema 1.
/// Todo el cambio va en una transacción: si falla, la base queda como estaba.
fn migrar(conexion: &Connection) -> Result<(), ErrorPersistencia> {
    let version: i64 = conexion.pragma_query_value(None, "user_version", |f| f.get(0))?;
    if version >= VERSION_ESQUEMA {
        return Ok(());
    }
    let transaccion = conexion.unchecked_transaction()?;
    if version < 2 {
        transaccion.execute_batch(MIGRACION_V2)?;
    }
    if version < 3 {
        transaccion.execute_batch(MIGRACION_V3)?;
    }
    transaccion.pragma_update(None, "user_version", VERSION_ESQUEMA)?;
    transaccion.commit()?;
    Ok(())
}

fn a_i64(valor: u64) -> Result<i64, ErrorPersistencia> {
    i64::try_from(valor)
        .map_err(|_| ErrorPersistencia::DatoNoValido(format!("valor demasiado grande: {valor}")))
}

fn a_u64(valor: i64) -> Result<u64, ErrorPersistencia> {
    u64::try_from(valor)
        .map_err(|_| ErrorPersistencia::DatoNoValido(format!("valor negativo: {valor}")))
}

fn ruta_a_texto(ruta: &Path) -> Result<String, ErrorPersistencia> {
    ruta.to_str().map(str::to_owned).ok_or_else(|| {
        ErrorPersistencia::DatoNoValido(format!("ruta no UTF-8: {}", ruta.display()))
    })
}

fn estado_a_texto(estado: Estado) -> &'static str {
    match estado {
        Estado::EnCola => "en_cola",
        Estado::Descargando => "descargando",
        Estado::Pausada => "pausada",
        Estado::Descargada => "descargada",
        Estado::Instalada => "instalada",
        Estado::Fallida => "fallida",
        Estado::Cancelada => "cancelada",
    }
}

fn protocolo_a_texto(protocolo: Protocolo) -> &'static str {
    match protocolo {
        Protocolo::Http => "http",
        Protocolo::Torrent => "torrent",
    }
}

fn texto_a_protocolo(texto: &str) -> Result<Protocolo, ErrorPersistencia> {
    match texto {
        "http" => Ok(Protocolo::Http),
        "torrent" => Ok(Protocolo::Torrent),
        otro => Err(ErrorPersistencia::DatoNoValido(format!(
            "protocolo «{otro}»"
        ))),
    }
}

fn texto_a_estado(texto: &str) -> Result<Estado, ErrorPersistencia> {
    match texto {
        "en_cola" => Ok(Estado::EnCola),
        "descargando" => Ok(Estado::Descargando),
        "pausada" => Ok(Estado::Pausada),
        "descargada" => Ok(Estado::Descargada),
        "instalada" => Ok(Estado::Instalada),
        "fallida" => Ok(Estado::Fallida),
        "cancelada" => Ok(Estado::Cancelada),
        otro => Err(ErrorPersistencia::DatoNoValido(format!(
            "estado desconocido: «{otro}»"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descarga(id: u64, estado: Estado) -> Descarga {
        Descarga {
            protocolo: Protocolo::Http,
            id,
            slug: format!("juego-{id}"),
            fuente: "fuente-prueba".to_owned(),
            url: format!("https://ejemplo.org/juego-{id}.zip"),
            parcial: PathBuf::from(format!("/datos/juego-{id}.parcial")),
            bytes_hechos: 42,
            bytes_totales: Some(100),
            etag: Some("\"v1\"".to_owned()),
            estado,
            error: None,
        }
    }

    #[test]
    fn guardar_y_cargar_conserva_descargas_e_identificador() {
        let mut almacen = Almacen::en_memoria().unwrap();
        let mut fallida = descarga(2, Estado::Fallida);
        fallida.error = Some("fuente revocada".to_owned());
        let descargas = vec![descarga(1, Estado::Pausada), fallida];

        almacen.guardar(&descargas, 3).unwrap();
        let cargado = almacen.cargar().unwrap();

        assert_eq!(cargado.descargas, descargas);
        assert_eq!(cargado.siguiente_id, 3);
    }

    #[test]
    fn guardar_sustituye_el_contenido_anterior() {
        let mut almacen = Almacen::en_memoria().unwrap();
        almacen
            .guardar(
                &[descarga(1, Estado::Pausada), descarga(2, Estado::Pausada)],
                3,
            )
            .unwrap();
        almacen
            .guardar(&[descarga(2, Estado::Cancelada)], 3)
            .unwrap();

        let cargado = almacen.cargar().unwrap();
        assert_eq!(cargado.descargas, vec![descarga(2, Estado::Cancelada)]);
    }

    #[test]
    fn sin_datos_guardados_la_cola_empieza_vacia() {
        let almacen = Almacen::en_memoria().unwrap();
        let cargado = almacen.cargar().unwrap();
        assert!(cargado.descargas.is_empty());
        assert_eq!(cargado.siguiente_id, 1);
    }

    #[test]
    fn todos_los_estados_sobreviven_al_guardado() {
        for estado in [
            Estado::EnCola,
            Estado::Descargando,
            Estado::Pausada,
            Estado::Descargada,
            Estado::Instalada,
            Estado::Fallida,
            Estado::Cancelada,
        ] {
            assert_eq!(texto_a_estado(estado_a_texto(estado)).unwrap(), estado);
        }
    }

    #[test]
    fn sin_carpeta_guardada_no_hay_carpeta_de_instalacion() {
        let almacen = Almacen::en_memoria().unwrap();
        assert_eq!(almacen.carpeta_instalacion().unwrap(), None);
    }

    #[test]
    fn la_carpeta_de_instalacion_se_guarda_y_se_sustituye() {
        let mut almacen = Almacen::en_memoria().unwrap();
        almacen
            .guardar_carpeta_instalacion(Path::new("/datos/juegos-a"))
            .unwrap();
        almacen
            .guardar_carpeta_instalacion(Path::new("/datos/juegos-b"))
            .unwrap();

        assert_eq!(
            almacen.carpeta_instalacion().unwrap(),
            Some(PathBuf::from("/datos/juegos-b"))
        );
    }

    #[test]
    fn un_estado_desconocido_se_rechaza() {
        assert!(texto_a_estado("inventado").is_err());
    }

    #[test]
    fn el_siguiente_identificador_nunca_queda_por_debajo_de_los_guardados() {
        let cola =
            crate::downloads::cola::Cola::restaurar(vec![descarga(5, Estado::Pausada)], 2, 1)
                .unwrap();
        assert_eq!(cola.siguiente_id(), 6);
    }

    #[test]
    fn restaurar_pasa_las_descargas_en_curso_a_pausadas_y_recupera_el_progreso() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("juego.parcial");
        std::fs::write(&parcial, vec![0_u8; 37]).unwrap();

        let mut almacen = Almacen::en_memoria().unwrap();
        let mut en_curso = descarga(1, Estado::Descargando);
        en_curso.parcial = parcial;
        almacen.guardar(&[en_curso], 2).unwrap();

        let gestor = crate::downloads::gestor::Gestor::restaurar(&almacen, 2).unwrap();
        let restaurada = gestor.get(1).unwrap();

        assert_eq!(restaurada.estado, Estado::Pausada);
        assert_eq!(restaurada.bytes_hechos, 37);
    }

    fn torrent(id: u64) -> TorrentGuardado {
        TorrentGuardado {
            id,
            slug: format!("juego-{id}"),
            fuente: "fuente-prueba".to_owned(),
            infohash: "a".repeat(40),
            torrent: vec![1, 2, 3, 4],
            carpeta_salida: PathBuf::from(format!("/datos/juego-{id}")),
            pausada: true,
        }
    }

    #[test]
    fn un_torrent_guardado_sobrevive_a_reabrir_la_base() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("descargas.sqlite");
        {
            let mut almacen = Almacen::abrir(&ruta).unwrap();
            almacen.guardar_torrent(&torrent(3)).unwrap();
        }

        let almacen = Almacen::abrir(&ruta).unwrap();

        assert_eq!(almacen.cargar_torrents().unwrap(), vec![torrent(3)]);
    }

    #[test]
    fn guardar_un_torrent_con_el_mismo_id_lo_sustituye() {
        let mut almacen = Almacen::en_memoria().unwrap();
        almacen.guardar_torrent(&torrent(3)).unwrap();
        let mut cambiado = torrent(3);
        cambiado.pausada = false;

        almacen.guardar_torrent(&cambiado).unwrap();

        assert_eq!(almacen.cargar_torrents().unwrap(), vec![cambiado]);
    }

    #[test]
    fn una_base_de_la_version_1_se_migra_sin_perder_descargas() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("descargas.sqlite");
        {
            let mut almacen = Almacen::abrir(&ruta).unwrap();
            almacen.guardar(&[descarga(1, Estado::Pausada)], 2).unwrap();
        }
        {
            // Deja la base como la escribía la versión 1: sin tabla de torrents y sin versión.
            let conexion = Connection::open(&ruta).unwrap();
            conexion
                .execute_batch(
                    "ALTER TABLE descargas DROP COLUMN protocolo;
                     DROP TABLE torrents;
                     PRAGMA user_version = 0;",
                )
                .unwrap();
        }

        let almacen = Almacen::abrir(&ruta).unwrap();

        let guardado = almacen.cargar().unwrap();
        assert_eq!(guardado.descargas.len(), 1);
        assert_eq!(guardado.descargas[0].id, 1);
        assert!(almacen.cargar_torrents().unwrap().is_empty());
        let version: i64 = almacen
            .conexion
            .pragma_query_value(None, "user_version", |f| f.get(0))
            .unwrap();
        assert_eq!(version, VERSION_ESQUEMA);
    }

    #[test]
    fn una_base_de_la_version_2_añade_el_protocolo_http_a_las_descargas() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("descargas.sqlite");
        {
            let mut almacen = Almacen::abrir(&ruta).unwrap();
            almacen.guardar(&[descarga(1, Estado::Pausada)], 2).unwrap();
        }
        {
            // Deja la base como la escribía la versión 2: sin columna protocolo, con torrents.
            let conexion = Connection::open(&ruta).unwrap();
            conexion
                .execute_batch(
                    "ALTER TABLE descargas DROP COLUMN protocolo;
                     PRAGMA user_version = 2;",
                )
                .unwrap();
        }

        let almacen = Almacen::abrir(&ruta).unwrap();

        let guardado = almacen.cargar().unwrap();
        assert_eq!(guardado.descargas[0].protocolo, Protocolo::Http);
        let version: i64 = almacen
            .conexion
            .pragma_query_value(None, "user_version", |f| f.get(0))
            .unwrap();
        assert_eq!(version, VERSION_ESQUEMA);
    }

    #[test]
    fn un_protocolo_torrent_sobrevive_al_guardado() {
        let mut almacen = Almacen::en_memoria().unwrap();
        let mut torrent = descarga(4, Estado::Pausada);
        torrent.protocolo = Protocolo::Torrent;
        almacen.guardar(std::slice::from_ref(&torrent), 5).unwrap();

        let guardado = almacen.cargar().unwrap();

        assert_eq!(guardado.descargas, vec![torrent]);
    }

    #[test]
    fn un_protocolo_desconocido_se_rechaza() {
        assert!(texto_a_protocolo("ftp").is_err());
    }
}
