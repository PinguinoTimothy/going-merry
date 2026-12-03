//! Verificación SHA-256 del archivo descargado.
//!
//! Lee el archivo en bloques, para no cargarlo entero en memoria. El hash
//! esperado llega del índice firmado, que solo admite minúsculas.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

use sha2::{Digest, Sha256};
use thiserror::Error;

const TAMANO_BLOQUE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ErrorVerificacion {
    #[error("no se pudo leer el archivo para verificarlo: {0}")]
    Lectura(String),
    #[error("el archivo descargado no coincide con su SHA-256 publicado")]
    NoCoincide,
}

/// Calcula el SHA-256 de un archivo en hexadecimal minúsculas, leyéndolo por bloques.
pub fn sha256_de_archivo(ruta: &Path) -> io::Result<String> {
    let mut archivo = File::open(ruta)?;
    let mut digest = Sha256::new();
    let mut bloque = vec![0_u8; TAMANO_BLOQUE];
    loop {
        let leidos = archivo.read(&mut bloque)?;
        if leidos == 0 {
            break;
        }
        digest.update(&bloque[..leidos]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// Comprueba que el archivo coincide con el hash esperado (en minúsculas).
pub fn comprobar_sha256(ruta: &Path, esperado: &str) -> Result<(), ErrorVerificacion> {
    let obtenido =
        sha256_de_archivo(ruta).map_err(|error| ErrorVerificacion::Lectura(error.to_string()))?;
    if obtenido == esperado {
        Ok(())
    } else {
        Err(ErrorVerificacion::NoCoincide)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_de(bytes: &[u8]) -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    #[test]
    fn el_hash_de_abc_coincide_con_el_vector_conocido() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("abc.bin");
        std::fs::write(&ruta, b"abc").unwrap();

        assert_eq!(
            sha256_de_archivo(&ruta).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn el_calculo_por_bloques_coincide_con_el_de_todo_el_archivo() {
        // Más de un bloque y un resto que no es múltiplo del tamaño de bloque.
        let contenido: Vec<u8> = (0..(3 * TAMANO_BLOQUE + 17))
            .map(|i| (i % 251) as u8)
            .collect();
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("grande.bin");
        std::fs::write(&ruta, &contenido).unwrap();

        assert_eq!(sha256_de_archivo(&ruta).unwrap(), hex_de(&contenido));
    }

    #[test]
    fn un_archivo_que_coincide_se_acepta() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("juego.zip");
        std::fs::write(&ruta, b"contenido").unwrap();

        assert!(comprobar_sha256(&ruta, &hex_de(b"contenido")).is_ok());
    }

    #[test]
    fn un_archivo_alterado_se_rechaza() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("juego.zip");
        std::fs::write(&ruta, b"contenido alterado").unwrap();

        assert_eq!(
            comprobar_sha256(&ruta, &hex_de(b"contenido")),
            Err(ErrorVerificacion::NoCoincide)
        );
    }

    #[test]
    fn un_archivo_inexistente_da_error_de_lectura() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("no-existe.zip");

        assert!(matches!(
            comprobar_sha256(&ruta, &hex_de(b"x")),
            Err(ErrorVerificacion::Lectura(_))
        ));
    }
}
