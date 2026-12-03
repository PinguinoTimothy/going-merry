//! Descarga HTTP reanudable con validación de cada redirección.
//!
//! - Los bytes se escriben en un archivo parcial. Si se interrumpe, la
//!   siguiente llamada continúa desde el tamaño del parcial (cabecera `Range`).
//! - Si el servidor no soporta rangos, se empieza de cero sin mezclar datos.
//! - Cada salto de redirección se valida contra los dominios y el esquema
//!   declarados por la fuente. Un salto no autorizado aborta la descarga.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use reqwest::{header, redirect, Client, Response, StatusCode, Url};
use thiserror::Error;
use tokio::fs::OpenOptions;
use tokio::io::AsyncWriteExt;

const EJECUTANDO: u8 = 0;
const PAUSA: u8 = 1;
const CANCELA: u8 = 2;
const MAX_REDIRECCIONES: usize = 5;

/// Señal compartida para pausar o cancelar una descarga en curso.
#[derive(Debug, Default)]
pub struct Control(AtomicU8);

impl Control {
    pub fn nuevo() -> Self {
        Self(AtomicU8::new(EJECUTANDO))
    }

    pub fn pedir_pausa(&self) {
        self.0.store(PAUSA, Ordering::SeqCst);
    }

    pub fn cancelar(&self) {
        self.0.store(CANCELA, Ordering::SeqCst);
    }

    /// Indica si se ha pedido cancelar. La extracción la consulta para parar a tiempo.
    pub fn cancelado(&self) -> bool {
        self.estado() == CANCELA
    }

    fn estado(&self) -> u8 {
        self.0.load(Ordering::SeqCst)
    }
}

/// Dominios y esquemas por los que se permite descargar.
/// En producción el esquema es solo `https`. Las pruebas usan `http` en localhost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Politica {
    pub dominios: Vec<String>,
    pub esquemas: Vec<String>,
}

impl Politica {
    pub fn produccion(dominios: Vec<String>) -> Self {
        Self {
            dominios,
            esquemas: vec!["https".to_owned()],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interrupcion {
    Pausa,
    Cancelacion,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resultado {
    Completa {
        bytes: u64,
        etag: Option<String>,
    },
    Interrumpida {
        bytes: u64,
        motivo: Interrupcion,
        etag: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorHttp {
    #[error("URL no permitida: {0}")]
    UrlNoPermitida(String),
    #[error("redirección a un destino no autorizado")]
    RedireccionNoPermitida,
    #[error("error de red: {0}")]
    Red(String),
    #[error("el servidor respondió con el código {0}")]
    Estado(u16),
    #[error("error al escribir el archivo: {0}")]
    Escritura(String),
    #[error("descarga incompleta: se esperaban {esperados} bytes y llegaron {recibidos}")]
    Incompleta { esperados: u64, recibidos: u64 },
    #[error("el archivo descargado no coincide con su SHA-256 publicado; se ha borrado para volver a descargarlo")]
    HashNoCoincide,
}

pub fn url_permitida(url: &Url, politica: &Politica) -> bool {
    politica.esquemas.iter().any(|e| e == url.scheme())
        && url.host_str().is_some_and(|host| {
            let host = host.to_ascii_lowercase();
            politica
                .dominios
                .iter()
                .any(|d| d.eq_ignore_ascii_case(&host))
        })
}

/// Cliente HTTP cuya política de redirección solo sigue destinos autorizados.
pub fn cliente(politica: &Politica) -> Result<Client, ErrorHttp> {
    let politica_redir = politica.clone();
    Client::builder()
        .redirect(redirect::Policy::custom(move |intento| {
            if intento.previous().len() >= MAX_REDIRECCIONES {
                return intento.error("demasiadas redirecciones");
            }
            if url_permitida(intento.url(), &politica_redir) {
                intento.follow()
            } else {
                intento.error("redirección a un destino no autorizado")
            }
        }))
        .connect_timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| ErrorHttp::Red(e.to_string()))
}

/// Descarga `url` en `parcial`, reanudando si ya existe. `progreso` recibe
/// (bytes en disco, total si se conoce) después de cada trozo.
pub async fn descargar(
    cliente: &Client,
    url: &str,
    parcial: &Path,
    politica: &Politica,
    etag_previo: Option<String>,
    control: &Control,
    mut progreso: impl FnMut(u64, Option<u64>),
) -> Result<Resultado, ErrorHttp> {
    let url_parseada = Url::parse(url).map_err(|_| ErrorHttp::UrlNoPermitida(url.to_owned()))?;
    if !url_permitida(&url_parseada, politica) {
        return Err(ErrorHttp::UrlNoPermitida(url.to_owned()));
    }

    let mut existente = tamano_archivo(parcial).await;
    let mut etag = etag_previo;
    let mut reintentado = false;

    loop {
        let mut peticion = cliente.get(url_parseada.clone());
        if existente > 0 {
            peticion = peticion.header(header::RANGE, format!("bytes={existente}-"));
            if let Some(valor) = &etag {
                peticion = peticion.header(header::IF_RANGE, valor.as_str());
            }
        }
        let respuesta = peticion.send().await.map_err(clasificar)?;

        // El rango guardado ya no es válido (el archivo cambió en el servidor): empezar de cero una vez.
        if respuesta.status() == StatusCode::RANGE_NOT_SATISFIABLE && existente > 0 && !reintentado
        {
            reintentado = true;
            existente = 0;
            etag = None;
            let _ = tokio::fs::remove_file(parcial).await;
            continue;
        }

        let parcial_aceptado = respuesta.status() == StatusCode::PARTIAL_CONTENT;
        if !parcial_aceptado && respuesta.status() != StatusCode::OK {
            return Err(ErrorHttp::Estado(respuesta.status().as_u16()));
        }

        let inicio = if parcial_aceptado { existente } else { 0 };
        let total = total_desde(&respuesta, inicio);
        let etag_nuevo = respuesta
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned)
            .or_else(|| etag.clone());

        return escribir_flujo(
            respuesta,
            parcial,
            parcial_aceptado,
            inicio,
            total,
            etag_nuevo,
            control,
            &mut progreso,
        )
        .await;
    }
}

#[allow(clippy::too_many_arguments)]
async fn escribir_flujo(
    respuesta: Response,
    parcial: &Path,
    anadir: bool,
    inicio: u64,
    total: Option<u64>,
    etag: Option<String>,
    control: &Control,
    progreso: &mut impl FnMut(u64, Option<u64>),
) -> Result<Resultado, ErrorHttp> {
    let mut archivo = abrir(parcial, anadir).await?;
    let mut bytes = inicio;
    progreso(bytes, total);

    let mut flujo = respuesta.bytes_stream();
    while let Some(trozo) = flujo.next().await {
        match control.estado() {
            CANCELA => {
                let _ = archivo.flush().await;
                return Ok(Resultado::Interrumpida {
                    bytes,
                    motivo: Interrupcion::Cancelacion,
                    etag,
                });
            }
            PAUSA => {
                let _ = archivo.flush().await;
                return Ok(Resultado::Interrumpida {
                    bytes,
                    motivo: Interrupcion::Pausa,
                    etag,
                });
            }
            _ => {}
        }

        let trozo = trozo.map_err(clasificar)?;
        archivo
            .write_all(&trozo)
            .await
            .map_err(|e| ErrorHttp::Escritura(e.to_string()))?;
        bytes += trozo.len() as u64;
        progreso(bytes, total);
    }

    archivo
        .flush()
        .await
        .map_err(|e| ErrorHttp::Escritura(e.to_string()))?;

    if let Some(esperados) = total {
        if bytes != esperados {
            return Err(ErrorHttp::Incompleta {
                esperados,
                recibidos: bytes,
            });
        }
    }
    Ok(Resultado::Completa { bytes, etag })
}

fn total_desde(respuesta: &Response, inicio: u64) -> Option<u64> {
    if respuesta.status() == StatusCode::PARTIAL_CONTENT {
        let desde_cabecera = respuesta
            .headers()
            .get(header::CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.rsplit('/').next())
            .and_then(|t| t.parse::<u64>().ok());
        return desde_cabecera.or_else(|| respuesta.content_length().map(|l| inicio + l));
    }
    respuesta.content_length()
}

async fn tamano_archivo(ruta: &Path) -> u64 {
    tokio::fs::metadata(ruta)
        .await
        .map(|m| m.len())
        .unwrap_or(0)
}

async fn abrir(ruta: &Path, anadir: bool) -> Result<tokio::fs::File, ErrorHttp> {
    let mut opciones = OpenOptions::new();
    opciones.create(true);
    if anadir {
        opciones.append(true);
    } else {
        opciones.write(true).truncate(true);
    }
    opciones
        .open(ruta)
        .await
        .map_err(|e| ErrorHttp::Escritura(e.to_string()))
}

fn clasificar(error: reqwest::Error) -> ErrorHttp {
    if error.is_redirect() {
        ErrorHttp::RedireccionNoPermitida
    } else {
        ErrorHttp::Red(error.to_string())
    }
}
