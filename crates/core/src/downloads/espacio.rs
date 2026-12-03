//! Decisión de espacio en disco antes de descargar o instalar.
//!
//! La decisión (`comprobar_espacio`) se prueba sin disco real. La lectura del
//! espacio libre (`espacio_libre`) pregunta al sistema operativo a través de `fs4`.

use std::io;
use std::path::Path;

use thiserror::Error;

/// Espacio disponible en bytes para el usuario actual en el volumen de `ruta`.
pub fn espacio_libre(ruta: &Path) -> io::Result<u64> {
    fs4::available_space(ruta)
}

/// Margen de seguridad: un 5 % del tamaño, con un mínimo de 512 MiB.
const MARGEN_PORCENTAJE: u64 = 5;
const MARGEN_MINIMO: u64 = 512 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("espacio insuficiente: hacen falta {necesario} bytes y hay {libre} libres")]
pub struct EspacioInsuficiente {
    pub necesario: u64,
    pub libre: u64,
}

/// Bytes que deben estar libres para descargar e instalar un archivo de `tamano` bytes.
pub fn espacio_necesario(tamano: u64) -> u64 {
    let margen = (tamano / 100 * MARGEN_PORCENTAJE).max(MARGEN_MINIMO);
    tamano.saturating_add(margen)
}

/// Comprueba que hay espacio libre suficiente para un archivo de `tamano` bytes.
pub fn comprobar_espacio(libre: u64, tamano: u64) -> Result<(), EspacioInsuficiente> {
    let necesario = espacio_necesario(tamano);
    if libre >= necesario {
        Ok(())
    } else {
        Err(EspacioInsuficiente { necesario, libre })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;
    const GIB: u64 = 1024 * MIB;

    #[test]
    fn un_archivo_pequeno_necesita_el_minimo_de_margen() {
        // 5 % de 1 GiB son ~51 MiB; el mínimo de 512 MiB manda.
        assert_eq!(espacio_necesario(GIB), GIB + 512 * MIB);
        assert_eq!(espacio_necesario(0), 512 * MIB);
    }

    #[test]
    fn un_archivo_grande_necesita_el_cinco_por_ciento_de_margen() {
        // 5 % de 100 GiB son 5 GiB, por encima del mínimo.
        assert_eq!(espacio_necesario(100 * GIB), 105 * GIB);
    }

    #[test]
    fn el_tamano_maximo_no_desborda() {
        assert_eq!(espacio_necesario(u64::MAX), u64::MAX);
    }

    #[test]
    fn con_espacio_exacto_se_acepta() {
        let tamano = GIB;
        assert!(comprobar_espacio(espacio_necesario(tamano), tamano).is_ok());
    }

    #[test]
    fn el_espacio_libre_del_directorio_temporal_se_puede_leer() {
        let dir = tempfile::tempdir().unwrap();
        assert!(espacio_libre(dir.path()).is_ok());
    }

    #[test]
    fn un_byte_menos_se_rechaza_con_las_cifras() {
        let tamano = GIB;
        let necesario = espacio_necesario(tamano);

        assert_eq!(
            comprobar_espacio(necesario - 1, tamano),
            Err(EspacioInsuficiente {
                necesario,
                libre: necesario - 1,
            })
        );
    }
}
