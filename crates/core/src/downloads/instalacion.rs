//! Instalación de un juego descargado: extracción segura y colocación atómica.
//!
//! La extracción rechaza rutas que salgan de la carpeta de destino (zip slip) y
//! entradas que sean enlaces simbólicos. El juego se extrae en una carpeta
//! temporal y solo se renombra a su nombre final cuando está completo, así que
//! una instalación interrumpida no deja un juego a medias.
//!
//! Las funciones reciben la carpeta como parámetro. La carpeta la elige el usuario en
//! los ajustes, o se usa la de por defecto (ver `carpeta.rs`).
//!
//! Cancelar a mitad de la instalación deja el equipo como estaba: ver `instalar_interrumpible`.

use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use thiserror::Error;

const SUFIJO_TEMPORAL: &str = ".instalando";
/// Tipo de archivo «enlace simbólico» en los permisos Unix guardados por el zip.
const TIPO_ENLACE: u32 = 0o120000;
const MASCARA_TIPO: u32 = 0o170000;

#[derive(Debug, Error)]
pub enum ErrorInstalacion {
    #[error("el archivo descargado no es un zip válido: {0}")]
    ArchivoNoValido(String),
    #[error("ruta no permitida en el archivo: «{0}»")]
    RutaNoPermitida(String),
    #[error("el archivo contiene un enlace simbólico, que no se permite: «{0}»")]
    EnlaceSimbolico(String),
    #[error("el identificador «{0}» no puede usarse como nombre de carpeta")]
    NombreInvalido(String),
    #[error("el juego ya está instalado en «{0}»")]
    YaInstalado(String),
    #[error("el juego no está instalado")]
    NoInstalado,
    #[error("error de disco durante la instalación: {0}")]
    Disco(String),
    #[error("la instalación se canceló")]
    Cancelada,
}

/// Convierte una ruta de entrada en una ruta dentro de `destino`, o la rechaza.
/// Acepta `\` como separador, porque muchos zips creados en Windows lo usan.
pub fn ruta_segura(destino: &Path, nombre: &str) -> Result<PathBuf, ErrorInstalacion> {
    let rechazada = || ErrorInstalacion::RutaNoPermitida(nombre.to_owned());
    if nombre.is_empty() || nombre.contains('\0') {
        return Err(rechazada());
    }
    let normalizado = nombre.replace('\\', "/");
    if normalizado.starts_with('/') {
        return Err(rechazada());
    }

    let mut relativa = PathBuf::new();
    for componente in normalizado.split('/') {
        match componente {
            "" | "." => {}
            ".." => return Err(rechazada()),
            // Letras de unidad («C:») y similares.
            c if c.contains(':') => return Err(rechazada()),
            c => relativa.push(c),
        }
    }
    if relativa.as_os_str().is_empty() {
        return Err(rechazada());
    }
    Ok(destino.join(relativa))
}

/// Indica si los permisos Unix de una entrada marcan un enlace simbólico.
pub fn es_enlace_simbolico(modo_unix: Option<u32>) -> bool {
    modo_unix.is_some_and(|modo| modo & MASCARA_TIPO == TIPO_ENLACE)
}

/// Comprueba que un identificador de juego sirve como nombre de carpeta.
fn validar_nombre(slug: &str) -> Result<(), ErrorInstalacion> {
    let valido = !slug.is_empty()
        && slug != "."
        && slug != ".."
        && slug
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if valido {
        Ok(())
    } else {
        Err(ErrorInstalacion::NombreInvalido(slug.to_owned()))
    }
}

/// Extrae un zip en `destino`, comprobando cada entrada antes de escribirla.
/// `cancelado` se consulta antes de cada entrada; si devuelve `true`, se para con `Cancelada`.
pub fn extraer_zip(
    archivo: &Path,
    destino: &Path,
    cancelado: &dyn Fn() -> bool,
) -> Result<(), ErrorInstalacion> {
    let fichero = File::open(archivo).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
    let mut zip = zip::ZipArchive::new(BufReader::new(fichero))
        .map_err(|e| ErrorInstalacion::ArchivoNoValido(e.to_string()))?;

    fs::create_dir_all(destino).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
    for indice in 0..zip.len() {
        if cancelado() {
            return Err(ErrorInstalacion::Cancelada);
        }
        let mut entrada = zip
            .by_index(indice)
            .map_err(|e| ErrorInstalacion::ArchivoNoValido(e.to_string()))?;
        let nombre = entrada.name().to_owned();
        if es_enlace_simbolico(entrada.unix_mode()) {
            return Err(ErrorInstalacion::EnlaceSimbolico(nombre));
        }
        let ruta = ruta_segura(destino, &nombre)?;

        if entrada.is_dir() {
            fs::create_dir_all(&ruta).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
            continue;
        }
        if let Some(padre) = ruta.parent() {
            fs::create_dir_all(padre).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
        }
        let mut salida = File::create(&ruta).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
        io::copy(&mut entrada, &mut salida).map_err(|e| ErrorInstalacion::Disco(e.to_string()))?;
    }
    Ok(())
}

/// Instala un juego en `carpeta_juegos/<slug>`. Solo aparece con su nombre final
/// cuando la extracción ha terminado. Si falla, no queda nada a medias.
pub fn instalar(
    archivo: &Path,
    carpeta_juegos: &Path,
    slug: &str,
) -> Result<PathBuf, ErrorInstalacion> {
    instalar_interrumpible(archivo, carpeta_juegos, slug, &|| false)
}

/// Como `instalar`, pero `cancelado` se consulta en tres puntos: antes de cada entrada
/// del zip, antes de colocar la carpeta y después de colocarla. Si alguna consulta
/// devuelve `true`, no queda nada instalado y el resultado es `Cancelada`.
/// Quien llama decide qué hacer con el archivo descargado.
pub fn instalar_interrumpible(
    archivo: &Path,
    carpeta_juegos: &Path,
    slug: &str,
    cancelado: &dyn Fn() -> bool,
) -> Result<PathBuf, ErrorInstalacion> {
    validar_nombre(slug)?;
    let definitiva = carpeta_juegos.join(slug);
    if definitiva.exists() {
        return Err(ErrorInstalacion::YaInstalado(
            definitiva.display().to_string(),
        ));
    }

    let temporal = carpeta_juegos.join(format!(".{slug}{SUFIJO_TEMPORAL}"));
    // Restos de un intento anterior interrumpido.
    let _ = fs::remove_dir_all(&temporal);

    if let Err(error) = extraer_zip(archivo, &temporal, cancelado) {
        let _ = fs::remove_dir_all(&temporal);
        return Err(error);
    }
    if cancelado() {
        let _ = fs::remove_dir_all(&temporal);
        return Err(ErrorInstalacion::Cancelada);
    }
    // Renombrar una carpeta dentro del mismo volumen es la colocación atómica.
    if let Err(error) = fs::rename(&temporal, &definitiva) {
        let _ = fs::remove_dir_all(&temporal);
        return Err(ErrorInstalacion::Disco(error.to_string()));
    }
    // Si se canceló justo al colocarla, se deshace: cancelar deja el equipo como estaba.
    if cancelado() {
        let _ = fs::remove_dir_all(&definitiva);
        return Err(ErrorInstalacion::Cancelada);
    }
    Ok(definitiva)
}

/// Borra un juego instalado. Solo toca `carpeta_juegos/<slug>` y nada fuera de ella.
pub fn desinstalar(carpeta_juegos: &Path, slug: &str) -> Result<(), ErrorInstalacion> {
    validar_nombre(slug)?;
    let ruta = carpeta_juegos.join(slug);
    if !ruta.is_dir() {
        return Err(ErrorInstalacion::NoInstalado);
    }
    fs::remove_dir_all(&ruta).map_err(|e| ErrorInstalacion::Disco(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip_de_una_entrada(ruta: &Path) {
        use std::io::Write;
        let archivo = fs::File::create(ruta).unwrap();
        let mut zip = zip::ZipWriter::new(archivo);
        zip.start_file("juego.exe", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"binario").unwrap();
        zip.finish().unwrap();
    }

    #[test]
    fn cancelar_en_cualquier_punto_no_deja_nada_instalado() {
        // Con una entrada hay tres consultas: antes de la entrada, antes de colocar
        // la carpeta y después de colocarla. Cancelar en cada una deja el equipo limpio.
        for en_consulta in 1..=3 {
            let dir = tempfile::tempdir().unwrap();
            let archivo = dir.path().join("juego.zip");
            zip_de_una_entrada(&archivo);
            let carpeta = dir.path().join("games");
            fs::create_dir_all(&carpeta).unwrap();

            let llamadas = std::cell::Cell::new(0);
            let cancelado = || {
                llamadas.set(llamadas.get() + 1);
                llamadas.get() == en_consulta
            };

            let resultado = instalar_interrumpible(&archivo, &carpeta, "ember-chess", &cancelado);
            assert!(
                matches!(resultado, Err(ErrorInstalacion::Cancelada)),
                "consulta {en_consulta}: {resultado:?}"
            );
            assert!(
                !carpeta.join("ember-chess").exists(),
                "consulta {en_consulta}"
            );
            assert!(
                !carpeta.join(".ember-chess.instalando").exists(),
                "consulta {en_consulta}"
            );
        }
    }

    fn raiz() -> PathBuf {
        PathBuf::from("/datos/juegos")
    }

    #[test]
    fn las_rutas_normales_quedan_dentro_del_destino() {
        assert_eq!(
            ruta_segura(&raiz(), "bin/juego.exe").unwrap(),
            raiz().join("bin").join("juego.exe")
        );
        assert_eq!(
            ruta_segura(&raiz(), "./a/b.txt").unwrap(),
            raiz().join("a").join("b.txt")
        );
    }

    #[test]
    fn las_rutas_que_salen_del_destino_se_rechazan() {
        for nombre in [
            "../fuera.txt",
            "a/../../fuera.txt",
            "a\\..\\..\\fuera.txt",
            "/etc/passwd",
            "\\windows\\system32",
            "C:/Windows/x.dll",
            "a/C:b",
            "",
            "./",
            "x\0y",
        ] {
            assert!(
                matches!(
                    ruta_segura(&raiz(), nombre),
                    Err(ErrorInstalacion::RutaNoPermitida(_))
                ),
                "debería rechazarse: {nombre:?}"
            );
        }
    }

    #[test]
    fn un_enlace_simbolico_se_detecta_por_sus_permisos() {
        assert!(es_enlace_simbolico(Some(0o120777)));
        assert!(!es_enlace_simbolico(Some(0o100644)));
        assert!(!es_enlace_simbolico(Some(0o040755)));
        assert!(!es_enlace_simbolico(None));
    }

    #[test]
    fn un_slug_con_separadores_no_sirve_como_carpeta() {
        assert!(validar_nombre("juego-1_ok").is_ok());
        assert!(validar_nombre("../otro").is_err());
        assert!(validar_nombre("a/b").is_err());
        assert!(validar_nombre("..").is_err());
        assert!(validar_nombre("").is_err());
    }

    #[test]
    fn un_archivo_que_no_es_zip_no_deja_nada_instalado() {
        let dir = tempfile::tempdir().unwrap();
        let archivo = dir.path().join("falso.zip");
        std::fs::write(&archivo, b"esto no es un zip").unwrap();
        let juegos = dir.path().join("juegos");
        std::fs::create_dir_all(&juegos).unwrap();

        let error = instalar(&archivo, &juegos, "ember-chess").unwrap_err();

        assert!(matches!(error, ErrorInstalacion::ArchivoNoValido(_)));
        assert!(!juegos.join("ember-chess").exists());
        assert!(!juegos.join(".ember-chess.instalando").exists());
    }

    /// Zip con entradas arbitrarias: (nombre, contenido, es_enlace). En un enlace, el contenido
    /// es el destino. Se usa `add_symlink` porque `unix_permissions` descarta los bits de tipo.
    fn zip_con(ruta: &Path, entradas: &[(&str, &[u8], bool)]) {
        use std::io::Write;
        let archivo = fs::File::create(ruta).unwrap();
        let mut zip = zip::ZipWriter::new(archivo);
        for (nombre, contenido, es_enlace) in entradas {
            let opciones = zip::write::SimpleFileOptions::default();
            if *es_enlace {
                zip.add_symlink(*nombre, String::from_utf8_lossy(contenido), opciones)
                    .unwrap();
            } else {
                zip.start_file(*nombre, opciones).unwrap();
                zip.write_all(contenido).unwrap();
            }
        }
        zip.finish().unwrap();
    }

    /// Prepara un directorio con el zip, la carpeta de juegos y un «fuera» donde nunca debe escribirse.
    fn escenario(entradas: &[(&str, &[u8], bool)]) -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let archivo = dir.path().join("malicioso.zip");
        zip_con(&archivo, entradas);
        let juegos = dir.path().join("juegos");
        fs::create_dir_all(&juegos).unwrap();
        (dir, archivo, juegos)
    }

    #[test]
    fn un_zip_con_salida_de_la_carpeta_no_escribe_fuera_ni_deja_restos() {
        // La primera entrada es válida: debe desaparecer junto con todo lo extraído antes del fallo.
        let (dir, archivo, juegos) = escenario(&[
            ("bin/juego.exe", b"valido", false),
            ("../escapado.txt", b"fuera", false),
        ]);

        let error = instalar(&archivo, &juegos, "ember-chess").unwrap_err();

        assert!(matches!(error, ErrorInstalacion::RutaNoPermitida(_)));
        assert!(
            !dir.path().join("escapado.txt").exists(),
            "no debe escribir fuera"
        );
        assert!(!juegos.join("ember-chess").exists());
        assert!(!juegos.join(".ember-chess.instalando").exists());
    }

    #[test]
    fn un_zip_con_ruta_absoluta_o_de_unidad_se_rechaza() {
        for nombre in [
            "/etc/pasada.txt",
            "C:/Windows/pasada.txt",
            "a/../../pasada.txt",
        ] {
            let (dir, archivo, juegos) = escenario(&[(nombre, b"x", false)]);

            let error = instalar(&archivo, &juegos, "ember-chess").unwrap_err();

            assert!(
                matches!(error, ErrorInstalacion::RutaNoPermitida(_)),
                "{nombre}"
            );
            assert!(!juegos.join("ember-chess").exists(), "{nombre}");
            assert!(!dir.path().join("pasada.txt").exists(), "{nombre}");
        }
    }

    #[test]
    fn un_zip_con_enlace_simbolico_se_rechaza_sin_crear_nada() {
        let (dir, archivo, juegos) = escenario(&[
            ("bin/juego.exe", b"valido", false),
            ("enlace", b"/etc/passwd", true),
        ]);

        let error = instalar(&archivo, &juegos, "ember-chess").unwrap_err();

        assert!(matches!(error, ErrorInstalacion::EnlaceSimbolico(_)));
        assert!(!juegos.join("ember-chess").exists());
        assert!(!juegos.join(".ember-chess.instalando").exists());
        assert!(!dir.path().join("enlace").exists());
    }

    #[test]
    fn desinstalar_un_juego_que_no_existe_da_error() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            desinstalar(dir.path(), "no-instalado"),
            Err(ErrorInstalacion::NoInstalado)
        ));
    }

    #[test]
    fn desinstalar_borra_solo_la_carpeta_del_juego() {
        let dir = tempfile::tempdir().unwrap();
        let juego = dir.path().join("ember-chess");
        std::fs::create_dir_all(juego.join("bin")).unwrap();
        std::fs::write(juego.join("bin").join("juego"), b"x").unwrap();
        let vecino = dir.path().join("otro");
        std::fs::create_dir_all(&vecino).unwrap();

        desinstalar(dir.path(), "ember-chess").unwrap();

        assert!(!juego.exists());
        assert!(vecino.exists());
    }
}
