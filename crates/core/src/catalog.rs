//! Catálogo en memoria con aplicación atómica de índices firmados.
//!
//! Un índice nuevo se verifica, se analiza y se valida antes de reemplazar
//! al actual. El reemplazo es una única asignación, así que ninguna consulta
//! ve un estado intermedio. Las revocaciones se aplican en cuanto entra el
//! índice; no hace falta reiniciar.

use thiserror::Error;

use crate::authorization::{self, Decision, EstadoCatalogo};
use crate::index::{self, ErrorIndice, Game, Index};
use crate::signing::{self, ClaveDeConfianza, ErrorFirma};

#[derive(Debug, Clone, PartialEq, Eq)]
struct IndiceAplicado {
    index: Index,
    payload_sha256: String,
}

/// Resultado de aplicar un sobre correcto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultadoAplicacion {
    /// El índice nuevo sustituyó al anterior.
    Aplicado { secuencia: u64 },
    /// Mismos bytes que el índice ya aplicado. No cambia nada.
    SinCambios,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorAplicacion {
    #[error("firma del índice: {0}")]
    Firma(#[from] ErrorFirma),
    #[error("índice inválido: {0}")]
    Indice(#[from] ErrorIndice),
    #[error("secuencia {recibida} no es mayor que la aplicada ({actual})")]
    SecuenciaAnterior { actual: u64, recibida: u64 },
    #[error("secuencia {0} repetida con contenido distinto")]
    SecuenciaRepetidaDistinta(u64),
}

/// Catálogo aplicado. Empieza vacío hasta que se aplica un índice verificado.
#[derive(Debug, Default)]
pub struct Catalogo {
    actual: Option<IndiceAplicado>,
}

impl Catalogo {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Verifica, analiza y aplica un sobre. Si algo falla, el catálogo no cambia.
    pub fn aplicar(
        &mut self,
        sobre_json: &str,
        claves: &[ClaveDeConfianza],
    ) -> Result<ResultadoAplicacion, ErrorAplicacion> {
        let verificado = signing::verificar(sobre_json, claves)?;
        let nuevo = index::analizar(&verificado.payload)?;

        if let Some(anterior) = &self.actual {
            let actual = anterior.index.sequence;
            let recibida = nuevo.sequence;
            if recibida < actual {
                return Err(ErrorAplicacion::SecuenciaAnterior { actual, recibida });
            }
            if recibida == actual {
                return if anterior.payload_sha256 == verificado.payload_sha256 {
                    Ok(ResultadoAplicacion::SinCambios)
                } else {
                    Err(ErrorAplicacion::SecuenciaRepetidaDistinta(recibida))
                };
            }
        }

        let secuencia = nuevo.sequence;
        self.actual = Some(IndiceAplicado {
            index: nuevo,
            payload_sha256: verificado.payload_sha256,
        });
        Ok(ResultadoAplicacion::Aplicado { secuencia })
    }

    pub fn secuencia(&self) -> Option<u64> {
        self.actual.as_ref().map(|a| a.index.sequence)
    }

    pub fn indice(&self) -> Option<&Index> {
        self.actual.as_ref().map(|a| &a.index)
    }

    /// Juegos visibles en el catálogo: solo los que tienen autorización vigente.
    pub fn juegos_visibles(&self) -> Vec<&Game> {
        let Some(index) = self.indice() else {
            return Vec::new();
        };
        index
            .games
            .iter()
            .filter(|g| {
                authorization::estado_juego(index, &g.slug) == Some(EstadoCatalogo::Listado)
            })
            .collect()
    }

    pub fn estado(&self, slug: &str) -> Option<EstadoCatalogo> {
        authorization::estado_juego(self.indice()?, slug)
    }

    /// Comprueba el acceso a un juego desde una fuente. Sin índice, se deniega.
    pub fn comprobar(&self, slug: &str, source_id: &str) -> Decision {
        match self.indice() {
            Some(index) => authorization::comprobar(index, slug, source_id),
            None => Decision::Denegada(authorization::Denegacion::SinIndice),
        }
    }
}
