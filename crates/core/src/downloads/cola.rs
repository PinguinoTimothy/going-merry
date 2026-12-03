//! Cola de descargas: máquina de estados pura, sin red ni disco.
//!
//! Todas las transiciones se validan aquí. Encolar pasa por la puerta de
//! autorización del catálogo, así que no puede existir una descarga de un
//! juego no autorizado.

use std::path::PathBuf;

use thiserror::Error;

use crate::authorization::{Decision, Denegacion};
use crate::catalog::Catalogo;
use crate::index::Protocolo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    EnCola,
    Descargando,
    Pausada,
    /// Todos los bytes están en el archivo parcial. Pendiente de verificación (Fase 6).
    Descargada,
    /// El juego está extraído en la carpeta de instalación. El archivo descargado ya se ha borrado.
    Instalada,
    Fallida,
    Cancelada,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descarga {
    pub id: u64,
    pub slug: String,
    pub fuente: String,
    /// Protocolo por el que se obtiene el archivo. Hoy todas las descargas son HTTP.
    pub protocolo: Protocolo,
    pub url: String,
    /// Archivo temporal donde se escriben los bytes. Permite reanudar.
    pub parcial: PathBuf,
    pub bytes_hechos: u64,
    pub bytes_totales: Option<u64>,
    pub etag: Option<String>,
    pub estado: Estado,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorCola {
    #[error("no existe la descarga {0}")]
    NoExiste(u64),
    #[error("la descarga {id} está en estado {estado:?}; no se puede {accion}")]
    Transicion {
        id: u64,
        estado: Estado,
        accion: &'static str,
    },
    #[error("el número de descargas simultáneas debe ser al menos 1")]
    LimiteInvalido,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorEncolado {
    #[error("no autorizado: {0}")]
    NoAutorizado(Denegacion),
    #[error("la URL no corresponde a ningún archivo del catálogo para esta fuente")]
    ArchivoDesconocido,
}

#[derive(Debug, Clone)]
pub struct Cola {
    descargas: Vec<Descarga>,
    siguiente_id: u64,
    maximo: usize,
}

impl Cola {
    pub fn nueva(maximo: usize) -> Result<Self, ErrorCola> {
        if maximo == 0 {
            return Err(ErrorCola::LimiteInvalido);
        }
        Ok(Self {
            descargas: Vec::new(),
            siguiente_id: 1,
            maximo,
        })
    }

    /// Reconstruye la cola desde datos guardados. Una descarga que estaba en curso
    /// pasa a pausada: al reiniciar no hay ninguna transferencia que la sostenga.
    /// El siguiente identificador nunca queda por debajo de los ya usados.
    pub(crate) fn restaurar(
        descargas: Vec<Descarga>,
        siguiente_id: u64,
        maximo: usize,
    ) -> Result<Self, ErrorCola> {
        if maximo == 0 {
            return Err(ErrorCola::LimiteInvalido);
        }
        let maximo_id = descargas.iter().map(|d| d.id).max().unwrap_or(0);
        let descargas = descargas
            .into_iter()
            .map(|mut d| {
                if d.estado == Estado::Descargando {
                    d.estado = Estado::Pausada;
                }
                d
            })
            .collect();
        Ok(Self {
            descargas,
            siguiente_id: siguiente_id.max(maximo_id.saturating_add(1)),
            maximo,
        })
    }

    pub(crate) fn siguiente_id(&self) -> u64 {
        self.siguiente_id
    }

    pub fn descargas(&self) -> &[Descarga] {
        &self.descargas
    }

    pub fn get(&self, id: u64) -> Option<&Descarga> {
        self.descargas.iter().find(|d| d.id == id)
    }

    pub fn activas(&self) -> usize {
        self.descargas
            .iter()
            .filter(|d| d.estado == Estado::Descargando)
            .count()
    }

    /// Identificadores que pueden empezar ahora, en orden de llegada, sin superar el límite.
    pub fn proximas(&self) -> Vec<u64> {
        let libres = self.maximo.saturating_sub(self.activas());
        self.descargas
            .iter()
            .filter(|d| d.estado == Estado::EnCola)
            .take(libres)
            .map(|d| d.id)
            .collect()
    }

    /// Añade una descarga sin comprobar autorización. Solo para uso interno y pruebas.
    fn insertar(&mut self, slug: &str, fuente: &str, url: &str, parcial: PathBuf) -> u64 {
        let id = self.siguiente_id;
        self.siguiente_id += 1;
        self.descargas.push(Descarga {
            id,
            slug: slug.to_owned(),
            fuente: fuente.to_owned(),
            protocolo: Protocolo::Http,
            url: url.to_owned(),
            parcial,
            bytes_hechos: 0,
            bytes_totales: None,
            etag: None,
            estado: Estado::EnCola,
            error: None,
        });
        id
    }

    fn buscar_mut(&mut self, id: u64) -> Result<&mut Descarga, ErrorCola> {
        self.descargas
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or(ErrorCola::NoExiste(id))
    }

    fn transicion(
        &mut self,
        id: u64,
        accion: &'static str,
        permitidos: &[Estado],
        nuevo: Estado,
    ) -> Result<&mut Descarga, ErrorCola> {
        let descarga = self.buscar_mut(id)?;
        if !permitidos.contains(&descarga.estado) {
            return Err(ErrorCola::Transicion {
                id,
                estado: descarga.estado,
                accion,
            });
        }
        descarga.estado = nuevo;
        Ok(descarga)
    }

    /// Pasa a descargando. Respeta el límite de simultáneas.
    pub fn iniciar(&mut self, id: u64) -> Result<(), ErrorCola> {
        let libres = self.maximo.saturating_sub(self.activas());
        let descarga = self.buscar_mut(id)?;
        if descarga.estado != Estado::EnCola {
            return Err(ErrorCola::Transicion {
                id,
                estado: descarga.estado,
                accion: "iniciar",
            });
        }
        if libres == 0 {
            return Err(ErrorCola::Transicion {
                id,
                estado: Estado::EnCola,
                accion: "iniciar (sin huecos libres)",
            });
        }
        descarga.estado = Estado::Descargando;
        Ok(())
    }

    pub fn pausar(&mut self, id: u64) -> Result<(), ErrorCola> {
        self.transicion(
            id,
            "pausar",
            &[Estado::EnCola, Estado::Descargando],
            Estado::Pausada,
        )?;
        Ok(())
    }

    pub fn reanudar(&mut self, id: u64) -> Result<(), ErrorCola> {
        let descarga = self.transicion(id, "reanudar", &[Estado::Pausada], Estado::EnCola)?;
        descarga.error = None;
        Ok(())
    }

    /// Cancela una descarga que no ha terminado. Los bytes se descartan con la cancelación.
    pub fn cancelar(&mut self, id: u64) -> Result<(), ErrorCola> {
        let descarga = self.transicion(
            id,
            "cancelar",
            &[Estado::EnCola, Estado::Descargando, Estado::Pausada],
            Estado::Cancelada,
        )?;
        descarga.bytes_hechos = 0;
        descarga.etag = None;
        Ok(())
    }

    /// Vuelve a encolar una descarga fallida (conserva los bytes) o cancelada (empieza de cero).
    pub fn reintentar(&mut self, id: u64) -> Result<(), ErrorCola> {
        let descarga = self.transicion(
            id,
            "reintentar",
            &[Estado::Fallida, Estado::Cancelada],
            Estado::EnCola,
        )?;
        descarga.error = None;
        Ok(())
    }

    pub fn actualizar_progreso(
        &mut self,
        id: u64,
        bytes_hechos: u64,
        bytes_totales: Option<u64>,
    ) -> Result<(), ErrorCola> {
        let descarga = self.buscar_mut(id)?;
        descarga.bytes_hechos = bytes_hechos;
        if bytes_totales.is_some() {
            descarga.bytes_totales = bytes_totales;
        }
        Ok(())
    }

    pub fn guardar_etag(&mut self, id: u64, etag: Option<String>) -> Result<(), ErrorCola> {
        self.buscar_mut(id)?.etag = etag;
        Ok(())
    }

    /// Marca como instalada una descarga cuyo juego ya está extraído.
    pub fn marcar_instalada(&mut self, id: u64) -> Result<(), ErrorCola> {
        self.transicion(
            id,
            "marcar_instalada",
            &[Estado::Descargada],
            Estado::Instalada,
        )?;
        Ok(())
    }

    /// Acepta también `Pausada`: si la última parte llegó justo al pausar, la descarga ya está completa.
    pub fn completar(&mut self, id: u64) -> Result<(), ErrorCola> {
        self.transicion(
            id,
            "completar",
            &[Estado::Descargando, Estado::Pausada],
            Estado::Descargada,
        )?;
        Ok(())
    }

    /// Detiene una descarga sin transferencia en curso porque su autorización ya no es válida.
    /// Queda pausada con el motivo visible y conserva los bytes: borrarlos es decisión del usuario.
    pub fn detener_con_motivo(&mut self, id: u64, motivo: &str) -> Result<(), ErrorCola> {
        let descarga = self.transicion(id, "detener", &[Estado::EnCola], Estado::Pausada)?;
        descarga.error = Some(motivo.to_owned());
        Ok(())
    }

    /// Guarda el motivo visible de una descarga pausada (por ejemplo, una revocación).
    pub fn establecer_motivo(&mut self, id: u64, motivo: &str) -> Result<(), ErrorCola> {
        let descarga =
            self.transicion(id, "establecer_motivo", &[Estado::Pausada], Estado::Pausada)?;
        descarga.error = Some(motivo.to_owned());
        Ok(())
    }

    pub fn fallar(&mut self, id: u64, mensaje: &str) -> Result<(), ErrorCola> {
        let descarga = self.transicion(id, "fallar", &[Estado::Descargando], Estado::Fallida)?;
        descarga.error = Some(mensaje.to_owned());
        Ok(())
    }
}

/// Encola una descarga solo si el catálogo autoriza el juego desde esa fuente
/// y la URL corresponde a un archivo registrado en el índice.
pub fn encolar_autorizado(
    cola: &mut Cola,
    catalogo: &Catalogo,
    slug: &str,
    fuente: &str,
    url: &str,
    parcial: PathBuf,
) -> Result<u64, ErrorEncolado> {
    match catalogo.comprobar(slug, fuente) {
        Decision::Permitida => {}
        Decision::Denegada(motivo) => return Err(ErrorEncolado::NoAutorizado(motivo)),
    }

    let indice = catalogo
        .indice()
        .ok_or(ErrorEncolado::NoAutorizado(Denegacion::SinIndice))?;
    let archivo_registrado = indice
        .games
        .iter()
        .filter(|g| g.slug == slug)
        .flat_map(|g| g.artifacts.iter())
        .any(|a| a.source_id == fuente && a.download_url.as_deref() == Some(url));
    if !archivo_registrado {
        return Err(ErrorEncolado::ArchivoDesconocido);
    }

    Ok(cola.insertar(slug, fuente, url, parcial))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cola_con(n: usize, maximo: usize) -> (Cola, Vec<u64>) {
        let mut cola = Cola::nueva(maximo).unwrap();
        let ids = (0..n)
            .map(|i| {
                cola.insertar(
                    "juego",
                    "fuente",
                    &format!("https://x/{i}"),
                    PathBuf::from("p"),
                )
            })
            .collect();
        (cola, ids)
    }

    #[test]
    fn el_limite_de_simultaneas_se_respeta() {
        let (mut cola, ids) = cola_con(3, 2);
        assert_eq!(cola.proximas(), vec![ids[0], ids[1]]);
        cola.iniciar(ids[0]).unwrap();
        cola.iniciar(ids[1]).unwrap();
        assert!(cola.proximas().is_empty());
        assert_eq!(
            cola.iniciar(ids[2]),
            Err(ErrorCola::Transicion {
                id: ids[2],
                estado: Estado::EnCola,
                accion: "iniciar (sin huecos libres)",
            })
        );
    }

    #[test]
    fn pausar_libera_un_hueco() {
        let (mut cola, ids) = cola_con(3, 2);
        cola.iniciar(ids[0]).unwrap();
        cola.iniciar(ids[1]).unwrap();
        cola.pausar(ids[0]).unwrap();
        assert_eq!(cola.proximas(), vec![ids[2]]);
    }

    #[test]
    fn reanudar_devuelve_la_descarga_a_la_cola() {
        let (mut cola, ids) = cola_con(1, 1);
        cola.iniciar(ids[0]).unwrap();
        cola.pausar(ids[0]).unwrap();
        cola.reanudar(ids[0]).unwrap();
        assert_eq!(cola.get(ids[0]).unwrap().estado, Estado::EnCola);
    }

    #[test]
    fn solo_una_descarga_completada_puede_marcarse_instalada() {
        let (mut cola, ids) = cola_con(2, 2);
        cola.iniciar(ids[0]).unwrap();
        cola.completar(ids[0]).unwrap();
        cola.marcar_instalada(ids[0]).unwrap();
        assert_eq!(cola.get(ids[0]).unwrap().estado, Estado::Instalada);

        assert!(matches!(
            cola.marcar_instalada(ids[1]),
            Err(ErrorCola::Transicion { .. })
        ));
    }

    #[test]
    fn no_se_puede_pausar_una_descarga_completada() {
        let (mut cola, ids) = cola_con(1, 1);
        cola.iniciar(ids[0]).unwrap();
        cola.completar(ids[0]).unwrap();
        assert!(matches!(
            cola.pausar(ids[0]),
            Err(ErrorCola::Transicion {
                accion: "pausar",
                ..
            })
        ));
    }

    #[test]
    fn cancelar_descarta_los_bytes_y_reintentar_empieza_de_cero() {
        let (mut cola, ids) = cola_con(1, 1);
        cola.actualizar_progreso(ids[0], 500, Some(1000)).unwrap();
        cola.guardar_etag(ids[0], Some("\"abc\"".into())).unwrap();
        cola.iniciar(ids[0]).unwrap();
        cola.cancelar(ids[0]).unwrap();
        cola.reintentar(ids[0]).unwrap();
        let d = cola.get(ids[0]).unwrap();
        assert_eq!(d.bytes_hechos, 0);
        assert_eq!(d.etag, None);
        assert_eq!(d.estado, Estado::EnCola);
    }

    #[test]
    fn un_fallo_conserva_los_bytes_para_reanudar() {
        let (mut cola, ids) = cola_con(1, 1);
        cola.iniciar(ids[0]).unwrap();
        cola.actualizar_progreso(ids[0], 500, Some(1000)).unwrap();
        cola.fallar(ids[0], "corte de red").unwrap();
        cola.reintentar(ids[0]).unwrap();
        assert_eq!(cola.get(ids[0]).unwrap().bytes_hechos, 500);
    }

    #[test]
    fn el_limite_cero_se_rechaza() {
        assert_eq!(Cola::nueva(0).unwrap_err(), ErrorCola::LimiteInvalido);
    }

    #[test]
    fn una_descarga_inexistente_da_error() {
        let mut cola = Cola::nueva(1).unwrap();
        assert_eq!(cola.pausar(99), Err(ErrorCola::NoExiste(99)));
    }
}
