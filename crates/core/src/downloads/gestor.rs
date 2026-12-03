//! Gestor de descargas: une la cola, las autorizaciones y el transporte HTTP.
//!
//! Es la única puerta por la que la aplicación inicia, pausa, reanuda o
//! cancela descargas. Cada arranque, reanudación o reintento vuelve a comprobar
//! la autorización del juego: una fuente revocada no inicia ni reanuda nada.
//! Los datos parciales de una descarga detenida por revocación se conservan.
//!
//! No depende de Tauri: la aplicación recibe los cambios mediante un callback.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use thiserror::Error;

use crate::authorization::{Decision, Denegacion};
use crate::catalog::Catalogo;
use crate::downloads::cola::{self, Cola, Descarga, ErrorCola, ErrorEncolado, Estado};
use crate::downloads::http::{self, Control, ErrorHttp, Interrupcion, Politica, Resultado};
use crate::downloads::instalacion;
use crate::downloads::persistencia::{Almacen, ErrorPersistencia};
use crate::downloads::verificacion;

/// Descargas simultáneas por defecto. La aplicación lo sustituye por el ajuste del usuario.
pub const SIMULTANEAS_POR_DEFECTO: usize = 2;

/// Intervalo mínimo entre avisos de progreso de una misma descarga.
const INTERVALO_AVISO: Duration = Duration::from_millis(250);

const EXTENSION_PARCIAL: &str = "parcial";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorGestor {
    #[error("todavía no hay carpeta de descargas configurada")]
    SinDirectorio,
    #[error("«{0}» no tiene un archivo descargable por HTTP de una fuente autorizada")]
    SinArchivoDescargable(String),
    #[error("ya hay una descarga de «{0}». Gestiónala desde la lista de descargas")]
    Duplicada(String),
    #[error("el identificador «{0}» no puede usarse como nombre de archivo")]
    NombreInvalido(String),
    #[error("la descarga {0} todavía se está deteniendo; vuelve a intentarlo en unos segundos")]
    EnDetencion(u64),
    #[error(transparent)]
    Cola(#[from] ErrorCola),
    #[error(transparent)]
    Encolado(#[from] ErrorEncolado),
}

/// Datos que la transferencia necesita para empezar.
#[derive(Debug)]
pub struct Arranque {
    pub id: u64,
    pub slug: String,
    /// Carpeta donde instalar al terminar. `None` deja el archivo descargado sin instalar.
    pub carpeta_instalacion: Option<PathBuf>,
    pub url: String,
    pub parcial: PathBuf,
    pub politica: Politica,
    /// SHA-256 publicado en el índice firmado para este archivo.
    pub sha256: String,
    pub etag: Option<String>,
    pub control: Arc<Control>,
}

/// Cambio de una descarga, para que la aplicación lo muestre.
#[derive(Debug, Clone)]
pub struct Evento {
    pub descarga: Descarga,
    /// Bytes por segundo desde el aviso anterior. 0 cuando no se puede medir.
    pub velocidad_bytes_s: u64,
}

pub type Notificador = Arc<dyn Fn(Evento) + Send + Sync>;

#[derive(Debug)]
struct Registro {
    politica: Politica,
    sha256: String,
    control: Option<Arc<Control>>,
}

#[derive(Debug)]
pub struct Gestor {
    cola: Cola,
    directorio: Option<PathBuf>,
    carpeta_instalacion: Option<PathBuf>,
    registros: HashMap<u64, Registro>,
}

impl Gestor {
    pub fn nuevo(simultaneas: usize) -> Result<Self, ErrorCola> {
        Ok(Self {
            cola: Cola::nueva(simultaneas)?,
            directorio: None,
            carpeta_instalacion: None,
            registros: HashMap::new(),
        })
    }

    /// Reconstruye el gestor desde lo guardado. No arranca nada: las descargas en cola
    /// vuelven a comprobar su autorización antes de empezar (ver `arrancables`).
    pub fn restaurar(almacen: &Almacen, simultaneas: usize) -> Result<Self, ErrorPersistencia> {
        let mut guardado = almacen.cargar()?;
        for descarga in &mut guardado.descargas {
            if matches!(
                descarga.estado,
                Estado::EnCola | Estado::Descargando | Estado::Pausada
            ) {
                // La reanudación continúa desde el tamaño real del archivo parcial.
                descarga.bytes_hechos = std::fs::metadata(&descarga.parcial)
                    .map(|m| m.len())
                    .unwrap_or(0);
            }
        }
        let cola = Cola::restaurar(guardado.descargas, guardado.siguiente_id, simultaneas)
            .map_err(|e| ErrorPersistencia::DatoNoValido(e.to_string()))?;
        Ok(Self {
            cola,
            directorio: None,
            carpeta_instalacion: None,
            registros: HashMap::new(),
        })
    }

    /// Guarda la cola. Los bytes se guardan con el último cambio de estado; al
    /// restaurar se recalculan desde el archivo parcial.
    pub fn persistir(&self, almacen: &mut Almacen) -> Result<(), ErrorPersistencia> {
        almacen.guardar(self.cola.descargas(), self.cola.siguiente_id())
    }

    /// Carpeta donde se guardan los archivos parciales.
    pub fn establecer_directorio(&mut self, directorio: PathBuf) {
        self.directorio = Some(directorio);
    }

    /// Carpeta donde se instalan los juegos al terminar su descarga. Las descargas ya
    /// arrancadas conservan la carpeta con la que empezaron.
    pub fn establecer_carpeta_instalacion(&mut self, carpeta: Option<PathBuf>) {
        self.carpeta_instalacion = carpeta;
    }

    /// Marca la descarga como instalada y borra su archivo. Solo si el estado lo permite.
    pub fn marcar_instalada(&mut self, id: u64, parcial: &Path) {
        if self.cola.marcar_instalada(id).is_ok() {
            borrar_parcial(parcial);
        }
    }

    /// Carpeta donde se instalan los juegos, si hay una configurada.
    pub fn carpeta_instalacion(&self) -> Option<&Path> {
        self.carpeta_instalacion.as_deref()
    }

    pub fn descargas(&self) -> &[Descarga] {
        self.cola.descargas()
    }

    pub fn get(&self, id: u64) -> Option<&Descarga> {
        self.cola.get(id)
    }

    /// Copia del estado actual de una descarga, para notificarla fuera del bloqueo.
    pub fn instantanea(&self, id: u64) -> Option<Descarga> {
        self.cola.get(id).cloned()
    }

    /// Encola la descarga de un juego autorizado. Solo un archivo HTTP de una
    /// fuente vigente puede entrar en la cola.
    pub fn encolar(&mut self, catalogo: &Catalogo, slug: &str) -> Result<u64, ErrorGestor> {
        let directorio = self.directorio.clone().ok_or(ErrorGestor::SinDirectorio)?;
        let parcial = ruta_parcial(&directorio, slug)?;

        let ocupado = self
            .cola
            .descargas()
            .iter()
            .any(|d| d.slug == slug && d.estado != Estado::Cancelada);
        if ocupado {
            return Err(ErrorGestor::Duplicada(slug.to_owned()));
        }

        let (fuente, url, politica, sha256) = elegir_archivo(catalogo, slug)?;
        let id = cola::encolar_autorizado(&mut self.cola, catalogo, slug, &fuente, &url, parcial)?;
        self.registros.insert(
            id,
            Registro {
                politica,
                sha256,
                control: None,
            },
        );
        Ok(id)
    }

    /// Pausa una descarga. Si la transferencia está en curso, se detiene en el siguiente trozo.
    pub fn pausar(&mut self, id: u64) -> Result<(), ErrorGestor> {
        self.cola.pausar(id)?;
        if let Some(control) = self.control(id) {
            control.pedir_pausa();
        }
        Ok(())
    }

    pub fn reanudar(&mut self, catalogo: &Catalogo, id: u64) -> Result<(), ErrorGestor> {
        let (slug, fuente) = self.preparar(id, &[Estado::Pausada], "reanudar")?;
        autorizar(catalogo, &slug, &fuente)?;
        self.cola.reanudar(id)?;
        Ok(())
    }

    /// Aplica una revocación a las descargas que no han terminado. Las que están en cola o
    /// en curso se pausan con un motivo; las ya pausadas reciben el motivo. Los datos parciales
    /// se conservan. Las instaladas y las terminadas no se tocan. Devuelve los identificadores
    /// afectados.
    pub fn revisar_autorizaciones(&mut self, catalogo: &Catalogo) -> Vec<u64> {
        let pendientes: Vec<(u64, String, String, Estado)> = self
            .cola
            .descargas()
            .iter()
            .filter(|d| {
                matches!(
                    d.estado,
                    Estado::EnCola | Estado::Descargando | Estado::Pausada
                )
            })
            .map(|d| (d.id, d.slug.clone(), d.fuente.clone(), d.estado))
            .collect();

        let mut afectadas = Vec::new();
        for (id, slug, fuente, estado) in pendientes {
            if autorizar(catalogo, &slug, &fuente).is_ok() {
                continue;
            }
            let pausada = match estado {
                Estado::Pausada => true,
                _ => self.pausar(id).is_ok(),
            };
            if pausada && self.cola.establecer_motivo(id, MOTIVO_REVOCADA).is_ok() {
                afectadas.push(id);
            }
        }
        afectadas
    }

    /// Cancela una descarga. Sus bytes parciales se borran.
    pub fn cancelar(&mut self, id: u64) -> Result<(), ErrorGestor> {
        self.cola.cancelar(id)?;
        match self.control(id) {
            // La transferencia en curso borra el parcial al terminar.
            Some(control) => control.cancelar(),
            None => {
                let parcial = self.cola.get(id).map(|d| d.parcial.clone());
                if let Some(parcial) = parcial {
                    borrar_parcial(&parcial);
                }
            }
        }
        Ok(())
    }

    pub fn reintentar(&mut self, catalogo: &Catalogo, id: u64) -> Result<(), ErrorGestor> {
        let (slug, fuente) =
            self.preparar(id, &[Estado::Fallida, Estado::Cancelada], "reintentar")?;
        autorizar(catalogo, &slug, &fuente)?;
        self.cola.reintentar(id)?;
        Ok(())
    }

    /// Arranca las descargas en cola que caben en el límite de simultáneas.
    /// Una descarga cuya autorización ya no es válida queda pausada con su motivo.
    pub fn arrancables(&mut self, catalogo: &Catalogo) -> Vec<Arranque> {
        let mut arranques = Vec::new();
        while let Some(id) = self.cola.proximas().first().copied() {
            let Some(descarga) = self.cola.get(id) else {
                break;
            };
            let slug = descarga.slug.clone();
            let fuente = descarga.fuente.clone();
            let url = descarga.url.clone();

            if let Err(error) = autorizar(catalogo, &slug, &fuente) {
                // Sin transferencia en curso: se detiene y conserva los bytes.
                if self
                    .cola
                    .detener_con_motivo(id, &error.to_string())
                    .is_err()
                {
                    break;
                }
                continue;
            }

            let (politica, sha256) = match self
                .registros
                .get(&id)
                .map(|r| (r.politica.clone(), r.sha256.clone()))
            {
                Some(par) => par,
                // Tras reiniciar no hay registro: se recupera del catálogo, pero solo si
                // el archivo que publica el catálogo es el mismo que guardó la descarga.
                None => match elegir_archivo(catalogo, &slug) {
                    Ok((_, url_catalogo, politica, sha256)) if url_catalogo == url => {
                        self.registros.insert(
                            id,
                            Registro {
                                politica: politica.clone(),
                                sha256: sha256.clone(),
                                control: None,
                            },
                        );
                        (politica, sha256)
                    }
                    _ => {
                        if self
                            .cola
                            .detener_con_motivo(id, "falta la configuración de la fuente")
                            .is_err()
                        {
                            break;
                        }
                        continue;
                    }
                },
            };

            if self.cola.iniciar(id).is_err() {
                break;
            }
            let Some(descarga) = self.cola.get(id) else {
                break;
            };
            let control = Arc::new(Control::nuevo());
            let arranque = Arranque {
                id,
                slug: descarga.slug.clone(),
                carpeta_instalacion: self.carpeta_instalacion.clone(),
                url: descarga.url.clone(),
                parcial: descarga.parcial.clone(),
                politica,
                sha256,
                etag: descarga.etag.clone(),
                control: Arc::clone(&control),
            };
            if let Some(registro) = self.registros.get_mut(&id) {
                registro.control = Some(control);
            }
            arranques.push(arranque);
        }
        arranques
    }

    /// Registra el avance de una transferencia en curso.
    pub fn progreso(&mut self, id: u64, bytes: u64, total: Option<u64>) {
        let _ = self.cola.actualizar_progreso(id, bytes, total);
    }

    /// Registra cómo terminó una transferencia y libera su hueco.
    pub fn finalizar(&mut self, id: u64, resultado: Result<Resultado, ErrorHttp>) {
        let Some(descarga) = self.cola.get(id) else {
            return;
        };
        let estado = descarga.estado;
        let parcial = descarga.parcial.clone();
        if let Some(registro) = self.registros.get_mut(&id) {
            registro.control = None;
        }

        match resultado {
            Ok(Resultado::Completa { bytes, etag }) => {
                self.registrar(id, bytes, etag);
                if estado == Estado::Cancelada {
                    borrar_parcial(&parcial);
                } else {
                    let _ = self.cola.completar(id);
                }
            }
            Ok(Resultado::Interrumpida {
                bytes,
                motivo: Interrupcion::Pausa,
                etag,
            }) => {
                self.registrar(id, bytes, etag);
                if estado == Estado::Cancelada {
                    borrar_parcial(&parcial);
                }
            }
            Ok(Resultado::Interrumpida {
                motivo: Interrupcion::Cancelacion,
                ..
            }) => borrar_parcial(&parcial),
            Err(error) => {
                // Los bytes que cuentan son los que hay en disco, también tras un error.
                let _ = self
                    .cola
                    .actualizar_progreso(id, bytes_en_disco(&parcial), None);
                match estado {
                    Estado::Descargando => {
                        let _ = self.cola.fallar(id, &error.to_string());
                    }
                    Estado::Cancelada => borrar_parcial(&parcial),
                    _ => {}
                }
            }
        }
    }

    fn registrar(&mut self, id: u64, bytes: u64, etag: Option<String>) {
        let _ = self.cola.actualizar_progreso(id, bytes, None);
        let _ = self.cola.guardar_etag(id, etag);
    }

    fn control(&self, id: u64) -> Option<Arc<Control>> {
        self.registros.get(&id)?.control.clone()
    }

    /// Hay una transferencia en curso que aún no ha terminado de detenerse.
    fn en_detencion_o_curso(&self, id: u64) -> bool {
        self.registros.get(&id).is_some_and(|r| r.control.is_some())
    }

    /// Valida el estado y devuelve el juego y la fuente, sin modificar nada.
    fn preparar(
        &self,
        id: u64,
        permitidos: &[Estado],
        accion: &'static str,
    ) -> Result<(String, String), ErrorGestor> {
        let descarga = self.cola.get(id).ok_or(ErrorCola::NoExiste(id))?;
        if !permitidos.contains(&descarga.estado) {
            return Err(ErrorCola::Transicion {
                id,
                estado: descarga.estado,
                accion,
            }
            .into());
        }
        if self.en_detencion_o_curso(id) {
            return Err(ErrorGestor::EnDetencion(id));
        }
        Ok((descarga.slug.clone(), descarga.fuente.clone()))
    }
}

/// Bloquea el gestor. Si un hilo anterior falló con el bloqueo tomado, el estado
/// se conserva tal cual y la aplicación sigue funcionando.
pub fn bloquear(gestor: &Mutex<Gestor>) -> MutexGuard<'_, Gestor> {
    gestor.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ejecuta una transferencia hasta que termina, se pausa o se cancela, y registra su resultado.
pub async fn ejecutar(gestor: Arc<Mutex<Gestor>>, arranque: Arranque, notificar: Notificador) {
    let Arranque {
        id,
        slug,
        carpeta_instalacion,
        url,
        parcial,
        politica,
        sha256,
        etag,
        control,
    } = arranque;

    let resultado = match http::cliente(&politica) {
        Err(error) => Err(error),
        Ok(cliente) => {
            let mut medidor = Medidor::nuevo(bytes_en_disco(&parcial));
            http::descargar(
                &cliente,
                &url,
                &parcial,
                &politica,
                etag,
                &control,
                |bytes, total| {
                    let (instantanea, velocidad) = {
                        let mut g = bloquear(&gestor);
                        g.progreso(id, bytes, total);
                        (g.instantanea(id), medidor.avanzar(bytes))
                    };
                    if let (Some(descarga), Some(velocidad)) = (instantanea, velocidad) {
                        notificar(Evento {
                            descarga,
                            velocidad_bytes_s: velocidad,
                        });
                    }
                },
            )
            .await
        }
    };
    let resultado = verificar_si_completa(resultado, &parcial, &sha256).await;
    let (resultado, instalada) = instalar_si_corresponde(
        resultado,
        &parcial,
        &slug,
        carpeta_instalacion,
        Arc::clone(&control),
    )
    .await;

    let instantanea = {
        let mut g = bloquear(&gestor);
        g.finalizar(id, resultado);
        if instalada {
            g.marcar_instalada(id, &parcial);
        }
        g.instantanea(id)
    };
    if let Some(descarga) = instantanea {
        notificar(Evento {
            descarga,
            velocidad_bytes_s: 0,
        });
    }
}

/// Si la transferencia terminó completa, comprueba su SHA-256. Un archivo que no
/// coincide se borra: reanudarlo no serviría, así que el siguiente intento empieza de cero.
async fn verificar_si_completa(
    resultado: Result<Resultado, ErrorHttp>,
    parcial: &Path,
    sha256: &str,
) -> Result<Resultado, ErrorHttp> {
    let (bytes, etag) = match resultado {
        Ok(Resultado::Completa { bytes, etag }) => (bytes, etag),
        otro => return otro,
    };
    let ruta = parcial.to_path_buf();
    let esperado = sha256.to_owned();
    let comprobacion =
        tokio::task::spawn_blocking(move || verificacion::comprobar_sha256(&ruta, &esperado))
            .await
            .map_err(|error| {
                ErrorHttp::Escritura(format!("la verificación se interrumpió: {error}"))
            })?;
    match comprobacion {
        Ok(()) => Ok(Resultado::Completa { bytes, etag }),
        Err(verificacion::ErrorVerificacion::NoCoincide) => {
            borrar_parcial(parcial);
            Err(ErrorHttp::HashNoCoincide)
        }
        Err(verificacion::ErrorVerificacion::Lectura(motivo)) => Err(ErrorHttp::Escritura(motivo)),
    }
}

/// Extrae un archivo verificado en la carpeta de instalación, fuera del bloqueo del gestor.
/// Devuelve si el juego quedó instalado. Si la extracción falla, la descarga falla y
/// conserva el archivo para reintentarla. Si se cancela durante la extracción, nada queda
/// instalado y la descarga termina como interrumpida por cancelación.
async fn instalar_si_corresponde(
    resultado: Result<Resultado, ErrorHttp>,
    parcial: &Path,
    slug: &str,
    carpeta: Option<PathBuf>,
    control: Arc<Control>,
) -> (Result<Resultado, ErrorHttp>, bool) {
    let Some(carpeta) = carpeta else {
        return (resultado, false);
    };
    let (bytes, etag) = match resultado {
        Ok(Resultado::Completa { bytes, etag }) => (bytes, etag),
        otro => return (otro, false),
    };

    let archivo = parcial.to_path_buf();
    let slug_owned = slug.to_owned();
    let extraccion = tokio::task::spawn_blocking(move || {
        instalacion::instalar_interrumpible(&archivo, &carpeta, &slug_owned, &|| {
            control.cancelado()
        })
    })
    .await;

    match extraccion {
        Ok(Ok(_)) => (Ok(Resultado::Completa { bytes, etag }), true),
        Ok(Err(instalacion::ErrorInstalacion::Cancelada)) => (
            Ok(Resultado::Interrumpida {
                bytes,
                motivo: Interrupcion::Cancelacion,
                etag,
            }),
            false,
        ),
        Ok(Err(error)) => (
            Err(ErrorHttp::Escritura(format!(
                "no se pudo instalar: {error}"
            ))),
            false,
        ),
        Err(error) => (
            Err(ErrorHttp::Escritura(format!(
                "la instalación se interrumpió: {error}"
            ))),
            false,
        ),
    }
}

/// Mide la velocidad entre avisos, sin avisar más de una vez por intervalo.
struct Medidor {
    instante: Instant,
    bytes: u64,
}

impl Medidor {
    fn nuevo(bytes: u64) -> Self {
        Self {
            instante: Instant::now(),
            bytes,
        }
    }

    /// Devuelve la velocidad si ya toca avisar; si no, None.
    fn avanzar(&mut self, bytes: u64) -> Option<u64> {
        let ahora = Instant::now();
        let transcurrido = ahora.duration_since(self.instante);
        if transcurrido < INTERVALO_AVISO {
            return None;
        }
        let velocidad =
            (bytes.saturating_sub(self.bytes) as f64 / transcurrido.as_secs_f64()) as u64;
        self.instante = ahora;
        self.bytes = bytes;
        Some(velocidad)
    }
}

/// Elige el primer archivo HTTP del juego cuya fuente esté autorizada.
fn elegir_archivo(
    catalogo: &Catalogo,
    slug: &str,
) -> Result<(String, String, Politica, String), ErrorGestor> {
    let Some(indice) = catalogo.indice() else {
        return Err(ErrorEncolado::NoAutorizado(Denegacion::SinIndice).into());
    };
    let juego = indice
        .games
        .iter()
        .find(|g| g.slug == slug)
        .ok_or(ErrorEncolado::NoAutorizado(Denegacion::JuegoDesconocido))?;

    let mut denegacion = None;
    for archivo in &juego.artifacts {
        let Some(url) = &archivo.download_url else {
            continue;
        };
        match catalogo.comprobar(slug, &archivo.source_id) {
            Decision::Permitida => {
                let Some(fuente) = indice.sources.iter().find(|s| s.id == archivo.source_id) else {
                    continue;
                };
                let politica = Politica::produccion(fuente.allowed_domains.clone());
                return Ok((
                    archivo.source_id.clone(),
                    url.clone(),
                    politica,
                    archivo.sha256.clone(),
                ));
            }
            Decision::Denegada(motivo) => {
                denegacion.get_or_insert(motivo);
            }
        }
    }

    match denegacion {
        Some(motivo) => Err(ErrorEncolado::NoAutorizado(motivo).into()),
        None => Err(ErrorGestor::SinArchivoDescargable(slug.to_owned())),
    }
}

fn autorizar(catalogo: &Catalogo, slug: &str, fuente: &str) -> Result<(), ErrorGestor> {
    match catalogo.comprobar(slug, fuente) {
        Decision::Permitida => Ok(()),
        Decision::Denegada(motivo) => Err(ErrorEncolado::NoAutorizado(motivo).into()),
    }
}

/// Motivo visible de una descarga detenida porque su fuente dejó de estar autorizada.
pub const MOTIVO_REVOCADA: &str =
    "La fuente ya no está autorizada. Los datos descargados se conservan en el equipo.";

/// Ruta del parcial. Solo admite identificadores sencillos, para que un slug
/// nunca pueda salir de la carpeta de descargas.
fn ruta_parcial(directorio: &Path, slug: &str) -> Result<PathBuf, ErrorGestor> {
    let valido = !slug.is_empty()
        && slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !valido {
        return Err(ErrorGestor::NombreInvalido(slug.to_owned()));
    }
    Ok(directorio.join(format!("{slug}.{EXTENSION_PARCIAL}")))
}

fn bytes_en_disco(parcial: &Path) -> u64 {
    std::fs::metadata(parcial).map(|m| m.len()).unwrap_or(0)
}

/// Borra el archivo parcial. Si no existe, no hay nada que borrar.
fn borrar_parcial(parcial: &Path) {
    let _ = std::fs::remove_file(parcial);
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[tokio::test]
    async fn una_descarga_con_el_hash_publicado_se_acepta() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("juego.parcial");
        std::fs::write(&parcial, b"contenido").unwrap();

        let resultado = verificar_si_completa(
            Ok(Resultado::Completa {
                bytes: 9,
                etag: None,
            }),
            &parcial,
            &sha256_hex(b"contenido"),
        )
        .await;

        assert!(matches!(resultado, Ok(Resultado::Completa { .. })));
        assert!(parcial.exists(), "un archivo válido no se borra");
    }

    #[tokio::test]
    async fn una_descarga_con_otro_hash_se_borra_y_falla() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("juego.parcial");
        std::fs::write(&parcial, b"contenido alterado").unwrap();

        let resultado = verificar_si_completa(
            Ok(Resultado::Completa {
                bytes: 18,
                etag: None,
            }),
            &parcial,
            &sha256_hex(b"contenido"),
        )
        .await;

        assert!(matches!(resultado, Err(ErrorHttp::HashNoCoincide)));
        assert!(
            !parcial.exists(),
            "un archivo que no coincide se borra para reiniciar"
        );
    }

    #[tokio::test]
    async fn un_archivo_que_no_se_puede_leer_da_error_sin_borrar_nada() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("no-existe.parcial");

        let resultado = verificar_si_completa(
            Ok(Resultado::Completa {
                bytes: 0,
                etag: None,
            }),
            &parcial,
            &sha256_hex(b"x"),
        )
        .await;

        assert!(matches!(resultado, Err(ErrorHttp::Escritura(_))));
    }
}

#[cfg(test)]
mod pruebas_instalacion {
    use super::*;
    use std::io::Write;

    fn escribir_zip(ruta: &Path, entradas: &[(&str, &[u8])]) {
        let archivo = std::fs::File::create(ruta).unwrap();
        let mut zip = zip::ZipWriter::new(archivo);
        let opciones = zip::write::SimpleFileOptions::default();
        for (nombre, contenido) in entradas {
            zip.start_file(*nombre, opciones).unwrap();
            zip.write_all(contenido).unwrap();
        }
        zip.finish().unwrap();
    }

    fn completa() -> Result<Resultado, ErrorHttp> {
        Ok(Resultado::Completa {
            bytes: 1,
            etag: None,
        })
    }

    #[tokio::test]
    async fn una_descarga_verificada_se_extrae_en_la_carpeta_de_instalacion() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("ember-chess.parcial");
        escribir_zip(&parcial, &[("juego.exe", b"binario")]);
        let carpeta = dir.path().join("games");

        let (resultado, instalada) = instalar_si_corresponde(
            completa(),
            &parcial,
            "ember-chess",
            Some(carpeta.clone()),
            Arc::new(Control::nuevo()),
        )
        .await;

        assert!(instalada);
        assert!(matches!(resultado, Ok(Resultado::Completa { .. })));
        assert_eq!(
            std::fs::read(carpeta.join("ember-chess").join("juego.exe")).unwrap(),
            b"binario"
        );
    }

    #[tokio::test]
    async fn si_la_carpeta_del_juego_ya_existe_la_descarga_falla_y_conserva_el_archivo() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("ember-chess.parcial");
        escribir_zip(&parcial, &[("juego.exe", b"binario")]);
        let carpeta = dir.path().join("games");
        std::fs::create_dir_all(carpeta.join("ember-chess")).unwrap();

        let (resultado, instalada) = instalar_si_corresponde(
            completa(),
            &parcial,
            "ember-chess",
            Some(carpeta),
            Arc::new(Control::nuevo()),
        )
        .await;

        assert!(!instalada);
        assert!(matches!(resultado, Err(ErrorHttp::Escritura(_))));
        assert!(parcial.exists());
    }

    #[tokio::test]
    async fn cancelar_antes_de_extraer_no_instala_y_termina_interrumpida() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("ember-chess.parcial");
        escribir_zip(&parcial, &[("juego.exe", b"binario")]);
        let carpeta = dir.path().join("games");
        let control = Arc::new(Control::nuevo());
        control.cancelar();

        let (resultado, instalada) = instalar_si_corresponde(
            completa(),
            &parcial,
            "ember-chess",
            Some(carpeta.clone()),
            control,
        )
        .await;

        assert!(!instalada);
        assert!(matches!(
            resultado,
            Ok(Resultado::Interrumpida {
                motivo: Interrupcion::Cancelacion,
                ..
            })
        ));
        assert!(!carpeta.join("ember-chess").exists());
    }

    #[tokio::test]
    async fn sin_carpeta_de_instalacion_el_archivo_se_queda_sin_instalar() {
        let dir = tempfile::tempdir().unwrap();
        let parcial = dir.path().join("ember-chess.parcial");
        escribir_zip(&parcial, &[("juego.exe", b"binario")]);

        let (resultado, instalada) = instalar_si_corresponde(
            completa(),
            &parcial,
            "ember-chess",
            None,
            Arc::new(Control::nuevo()),
        )
        .await;

        assert!(!instalada);
        assert!(matches!(resultado, Ok(Resultado::Completa { .. })));
        assert!(parcial.exists());
    }
}

/// Camino completo de una descarga: encolado con el catálogo firmado de prueba, transferencia
/// real por HTTP, verificación, extracción e instalación. El servidor es local (127.0.0.1)
/// y la política de la transferencia se construye aquí, no en producción: `ejecutar` recibe
/// la política ya decidida, así que la comprobación de autorización (`arrancables`) no cambia.
#[cfg(test)]
mod pruebas_ejecucion_completa {
    use super::*;
    use ed25519_dalek::SigningKey;
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Write};
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use crate::signing::ClaveDeConfianza;

    const INDICE_FIRMADO: &str = include_str!("../../../../fixtures/indice-prueba.firmado.json");
    const SLUG: &str = "ember-chess";

    fn catalogo_firmado() -> Catalogo {
        let clave = SigningKey::from_bytes(&[7u8; 32]);
        let claves = vec![ClaveDeConfianza {
            key_id: "clave-prueba".to_owned(),
            clave_publica: clave.verifying_key().to_bytes(),
        }];
        let mut catalogo = Catalogo::nuevo();
        catalogo
            .aplicar(INDICE_FIRMADO, &claves)
            .expect("el índice de prueba debe aplicarse");
        catalogo
    }

    fn sha256_hex(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// Zip en memoria con un único archivo.
    fn zip_de_prueba() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("bin/juego.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"binario de prueba").unwrap();
        zip.finish().unwrap().into_inner()
    }

    async fn servidor_con(cuerpo: Vec<u8>) -> MockServer {
        let servidor = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/juego.zip"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(cuerpo))
            .mount(&servidor)
            .await;
        servidor
    }

    /// Encola el juego con el catálogo firmado y devuelve el gestor, el id y la descarga lista para arrancar.
    fn encolar_y_arrancar(dir: &Path) -> (Gestor, u64) {
        let mut gestor = Gestor::nuevo(1).unwrap();
        gestor.establecer_directorio(dir.join("descargas"));
        std::fs::create_dir_all(dir.join("descargas")).unwrap();
        let id = gestor.encolar(&catalogo_firmado(), SLUG).unwrap();
        gestor.cola.iniciar(id).unwrap();
        (gestor, id)
    }

    fn arranque_local(
        id: u64,
        gestor: &Gestor,
        servidor: &MockServer,
        carpeta: &Path,
        sha256: String,
    ) -> Arranque {
        let descarga = gestor.instantanea(id).unwrap();
        Arranque {
            id,
            slug: SLUG.to_owned(),
            carpeta_instalacion: Some(carpeta.to_path_buf()),
            url: format!("{}/juego.zip", servidor.uri()),
            parcial: descarga.parcial.clone(),
            politica: Politica {
                dominios: vec!["127.0.0.1".to_owned()],
                esquemas: vec!["http".to_owned()],
            },
            sha256,
            etag: None,
            control: Arc::new(Control::nuevo()),
        }
    }

    #[tokio::test]
    async fn una_descarga_autorizada_se_transfiere_verifica_e_instala() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_de_prueba();
        let servidor = servidor_con(zip.clone()).await;
        let (gestor, id) = encolar_y_arrancar(dir.path());
        let carpeta = dir.path().join("games");
        let arranque = arranque_local(id, &gestor, &servidor, &carpeta, sha256_hex(&zip));
        let parcial = arranque.parcial.clone();

        let gestor = Arc::new(Mutex::new(gestor));
        let notificar: Notificador = Arc::new(|_: Evento| {});
        ejecutar(Arc::clone(&gestor), arranque, notificar).await;

        let g = bloquear(&gestor);
        assert_eq!(g.instantanea(id).unwrap().estado, Estado::Instalada);
        assert_eq!(
            std::fs::read(carpeta.join(SLUG).join("bin").join("juego.exe")).unwrap(),
            b"binario de prueba"
        );
        assert!(!parcial.exists(), "el zip se borra al instalar");
        assert!(!carpeta.join(format!(".{SLUG}.instalando")).exists());
    }

    #[tokio::test]
    async fn un_archivo_con_otro_hash_falla_sin_instalar_ni_dejar_restos() {
        let dir = tempfile::tempdir().unwrap();
        let zip = zip_de_prueba();
        let servidor = servidor_con(zip).await;
        let (gestor, id) = encolar_y_arrancar(dir.path());
        let carpeta = dir.path().join("games");
        let arranque = arranque_local(id, &gestor, &servidor, &carpeta, "0".repeat(64));
        let parcial = arranque.parcial.clone();

        let gestor = Arc::new(Mutex::new(gestor));
        let notificar: Notificador = Arc::new(|_: Evento| {});
        ejecutar(Arc::clone(&gestor), arranque, notificar).await;

        let g = bloquear(&gestor);
        let descarga = g.instantanea(id).unwrap();
        assert_eq!(descarga.estado, Estado::Fallida);
        assert!(descarga.error.unwrap_or_default().contains("SHA-256"));
        assert!(!parcial.exists(), "un archivo con hash incorrecto se borra");
        assert!(!carpeta.join(SLUG).exists());
    }
}

/// Revocación en caliente: al aplicar un índice que retira una fuente, las descargas no
/// terminadas de esa fuente se detienen, conservan sus datos y reciben un motivo.
#[cfg(test)]
mod pruebas_revocacion {
    use super::*;
    use ed25519_dalek::SigningKey;

    use crate::signing::ClaveDeConfianza;

    /// Índice 1: `orbital-drift` autorizado desde `nebula-tienda`.
    const INDICE_1: &str = include_str!("../../../../fixtures/indice-prueba.firmado.json");
    /// Índice 2: revoca `nebula-tienda`, la fuente de `orbital-drift`.
    const INDICE_2: &str = include_str!("../../../../fixtures/indice-prueba-2.firmado.json");
    const SLUG: &str = "orbital-drift";

    fn catalogo_desde(sobre: &str) -> Catalogo {
        let clave = SigningKey::from_bytes(&[7u8; 32]);
        let claves = vec![ClaveDeConfianza {
            key_id: "clave-prueba".to_owned(),
            clave_publica: clave.verifying_key().to_bytes(),
        }];
        let mut catalogo = Catalogo::nuevo();
        catalogo
            .aplicar(sobre, &claves)
            .expect("el índice de prueba debe aplicarse");
        catalogo
    }

    /// Gestor con `orbital-drift` en cola, con su parcial ya escrito en disco.
    fn gestor_con_descarga(dir: &Path) -> (Gestor, u64, PathBuf) {
        let mut gestor = Gestor::nuevo(1).unwrap();
        gestor.establecer_directorio(dir.to_path_buf());
        let id = gestor.encolar(&catalogo_desde(INDICE_1), SLUG).unwrap();
        let parcial = gestor.instantanea(id).unwrap().parcial;
        std::fs::write(&parcial, b"datos ya descargados").unwrap();
        (gestor, id, parcial)
    }

    #[test]
    fn una_descarga_en_cola_se_pausa_con_motivo_y_conserva_sus_datos() {
        let dir = tempfile::tempdir().unwrap();
        let (mut gestor, id, parcial) = gestor_con_descarga(dir.path());

        let afectadas = gestor.revisar_autorizaciones(&catalogo_desde(INDICE_2));

        assert_eq!(afectadas, vec![id]);
        let descarga = gestor.instantanea(id).unwrap();
        assert_eq!(descarga.estado, Estado::Pausada);
        assert_eq!(descarga.error.as_deref(), Some(MOTIVO_REVOCADA));
        assert_eq!(std::fs::read(&parcial).unwrap(), b"datos ya descargados");
    }

    #[test]
    fn una_descarga_en_curso_se_pausa_y_no_se_puede_reanudar() {
        let dir = tempfile::tempdir().unwrap();
        let (mut gestor, id, parcial) = gestor_con_descarga(dir.path());
        gestor.cola.iniciar(id).unwrap();

        let afectadas = gestor.revisar_autorizaciones(&catalogo_desde(INDICE_2));

        assert_eq!(afectadas, vec![id]);
        assert_eq!(gestor.instantanea(id).unwrap().estado, Estado::Pausada);
        assert!(parcial.exists());
        // Reanudar vuelve a comprobar la autorización con el índice nuevo.
        assert!(gestor.reanudar(&catalogo_desde(INDICE_2), id).is_err());
    }

    #[test]
    fn una_descarga_pausada_recibe_el_motivo() {
        let dir = tempfile::tempdir().unwrap();
        let (mut gestor, id, _) = gestor_con_descarga(dir.path());
        gestor.pausar(id).unwrap();

        let afectadas = gestor.revisar_autorizaciones(&catalogo_desde(INDICE_2));

        assert_eq!(afectadas, vec![id]);
        assert_eq!(
            gestor.instantanea(id).unwrap().error.as_deref(),
            Some(MOTIVO_REVOCADA)
        );
    }

    #[test]
    fn si_la_fuente_sigue_autorizada_no_cambia_nada() {
        let dir = tempfile::tempdir().unwrap();
        let (mut gestor, id, _) = gestor_con_descarga(dir.path());

        let afectadas = gestor.revisar_autorizaciones(&catalogo_desde(INDICE_1));

        assert!(afectadas.is_empty());
        assert_eq!(gestor.instantanea(id).unwrap().estado, Estado::EnCola);
    }
}
