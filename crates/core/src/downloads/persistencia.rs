//! Persistencia de la cola de descargas en SQLite.
//!
//! Guarda cada descarga y el siguiente identificador. No guarda el progreso
//! intermedio: al reanudar, el tamaño del archivo parcial indica hasta dónde
//! llegó la descarga. No depende de Tauri.

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::downloads::cola::{Descarga, Estado};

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
                    (id, slug, fuente, url, parcial, bytes_hechos, bytes_totales, etag, estado, error)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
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
            "SELECT id, slug, fuente, url, parcial, bytes_hechos, bytes_totales, etag, estado, error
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
}
