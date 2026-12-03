//! Carpeta donde se instalan los juegos.
//!
//! Valor por defecto: `%LOCALAPPDATA%\going-merry\games`. Antes de aceptar una
//! carpeta elegida por el usuario, se crea si falta y se comprueba que se
//! puede escribir en ella.

use std::path::{Path, PathBuf};

use thiserror::Error;

const SUBCARPETA_APP: &str = "going-merry";
const SUBCARPETA_JUEGOS: &str = "games";
const ARCHIVO_PRUEBA: &str = ".permiso-escritura";

#[derive(Debug, Error)]
pub enum ErrorCarpeta {
    #[error("no se puede crear la carpeta: {0}")]
    NoSeCrea(String),
    #[error("no se puede escribir en la carpeta: {0}")]
    SinEscritura(String),
}

/// Carpeta por defecto a partir de `%LOCALAPPDATA%`.
///
/// Recibe el valor de la variable como parámetro para poder probarlo en
/// cualquier sistema. Devuelve `None` si no hay valor o está vacío.
pub fn carpeta_por_defecto(local_app_data: Option<&Path>) -> Option<PathBuf> {
    let base = local_app_data?;
    if base.as_os_str().is_empty() {
        return None;
    }
    Some(base.join(SUBCARPETA_APP).join(SUBCARPETA_JUEGOS))
}

/// Carpeta que se usa al instalar: la elegida por el usuario o, si no hay, la de por defecto.
pub fn carpeta_efectiva(elegida: Option<PathBuf>, por_defecto: Option<PathBuf>) -> Option<PathBuf> {
    elegida.or(por_defecto)
}

/// Crea la carpeta si falta y comprueba que se puede escribir en ella.
///
/// Solo acepta rutas absolutas. Una ruta vacía o relativa haría que el
/// archivo de prueba se escribiera en el directorio actual.
/// Escribe y borra un archivo de prueba. No deja nada en la carpeta si
/// tiene éxito.
pub fn comprobar_carpeta(ruta: &Path) -> Result<(), ErrorCarpeta> {
    if ruta.as_os_str().is_empty() {
        return Err(ErrorCarpeta::NoSeCrea("la ruta está vacía".to_string()));
    }
    if !ruta.is_absolute() {
        return Err(ErrorCarpeta::NoSeCrea(
            "la ruta debe ser absoluta, por ejemplo C:\\Juegos".to_string(),
        ));
    }
    std::fs::create_dir_all(ruta).map_err(|e| ErrorCarpeta::NoSeCrea(e.to_string()))?;

    let prueba = ruta.join(ARCHIVO_PRUEBA);
    std::fs::write(&prueba, b"").map_err(|e| ErrorCarpeta::SinEscritura(e.to_string()))?;
    std::fs::remove_file(&prueba).map_err(|e| ErrorCarpeta::SinEscritura(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_carpeta_por_defecto_sigue_la_ruta_acordada() {
        let base = Path::new("C:\\Usuarios\\ana\\AppData\\Local");
        assert_eq!(
            carpeta_por_defecto(Some(base)),
            Some(base.join("going-merry").join("games"))
        );
    }

    #[test]
    fn sin_local_app_data_no_hay_carpeta_por_defecto() {
        assert_eq!(carpeta_por_defecto(None), None);
        assert_eq!(carpeta_por_defecto(Some(Path::new(""))), None);
    }

    #[test]
    fn la_carpeta_elegida_tiene_prioridad_sobre_la_de_por_defecto() {
        let elegida = PathBuf::from("/mis-juegos");
        let defecto = PathBuf::from("/por-defecto");

        assert_eq!(
            carpeta_efectiva(Some(elegida.clone()), Some(defecto.clone())),
            Some(elegida)
        );
        assert_eq!(carpeta_efectiva(None, Some(defecto.clone())), Some(defecto));
        assert_eq!(carpeta_efectiva(None, None), None);
    }

    #[test]
    fn crea_la_carpeta_si_falta_y_no_deja_restos() {
        let raiz = tempfile::tempdir().unwrap();
        let ruta = raiz.path().join("a").join("games");

        comprobar_carpeta(&ruta).unwrap();

        assert!(ruta.is_dir());
        assert!(!ruta.join(ARCHIVO_PRUEBA).exists());
    }

    #[test]
    fn una_ruta_vacia_o_relativa_se_rechaza_sin_tocar_el_disco() {
        assert!(matches!(
            comprobar_carpeta(Path::new("")),
            Err(ErrorCarpeta::NoSeCrea(_))
        ));
        assert!(matches!(
            comprobar_carpeta(Path::new("juegos-relativos")),
            Err(ErrorCarpeta::NoSeCrea(_))
        ));
        assert!(!Path::new("juegos-relativos").exists());
    }

    #[test]
    fn una_ruta_bajo_un_archivo_no_se_puede_crear() {
        let raiz = tempfile::tempdir().unwrap();
        let archivo = raiz.path().join("bloqueo");
        std::fs::write(&archivo, b"x").unwrap();

        let resultado = comprobar_carpeta(&archivo.join("games"));

        assert!(matches!(resultado, Err(ErrorCarpeta::NoSeCrea(_))));
    }
}
