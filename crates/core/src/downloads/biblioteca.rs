//! Biblioteca local: qué juegos hay instalados en este equipo.
//!
//! La fuente de verdad es la cola de descargas. Una descarga en estado `Instalada`
//! corresponde a un juego extraído en `carpeta_instalacion/<slug>`. Si esa carpeta
//! ya no existe (la borró el usuario a mano), el juego no se muestra. No depende de Tauri.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::downloads::cola::{Descarga, Estado};

/// Juego instalado tal como lo ve la biblioteca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JuegoInstalado {
    pub slug: String,
    /// Título del catálogo. Si el juego ya no está en el catálogo, es el identificador.
    pub titulo: String,
    pub ruta: PathBuf,
}

/// Lista los juegos instalados, ordenados por título.
///
/// `titulo_de` devuelve el título del catálogo para un identificador, si lo conoce.
/// Cada juego aparece una sola vez aunque tenga varias descargas registradas.
pub fn juegos_instalados(
    descargas: &[Descarga],
    carpeta_instalacion: Option<&Path>,
    titulo_de: impl Fn(&str) -> Option<String>,
) -> Vec<JuegoInstalado> {
    let Some(carpeta) = carpeta_instalacion else {
        return Vec::new();
    };

    let mut vistos = HashSet::new();
    let mut juegos = Vec::new();
    for descarga in descargas {
        if descarga.estado != Estado::Instalada || !vistos.insert(descarga.slug.as_str()) {
            continue;
        }
        let ruta = carpeta.join(&descarga.slug);
        if !ruta.is_dir() {
            continue;
        }
        let titulo = titulo_de(&descarga.slug).unwrap_or_else(|| descarga.slug.clone());
        juegos.push(JuegoInstalado {
            slug: descarga.slug.clone(),
            titulo,
            ruta,
        });
    }
    juegos.sort_by(|a, b| a.titulo.cmp(&b.titulo));
    juegos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn descarga(id: u64, slug: &str, estado: Estado) -> Descarga {
        Descarga {
            protocolo: crate::index::Protocolo::Http,
            id,
            slug: slug.to_owned(),
            fuente: "fuente-prueba".to_owned(),
            url: "https://ejemplo.invalid/juego.zip".to_owned(),
            parcial: PathBuf::from("/no-usado/juego.parcial"),
            bytes_hechos: 0,
            bytes_totales: None,
            etag: None,
            estado,
            error: None,
        }
    }

    fn sin_titulos(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn solo_muestra_las_instaladas_cuya_carpeta_existe() {
        let dir = tempfile::tempdir().unwrap();
        let carpeta = dir.path().join("games");
        std::fs::create_dir_all(carpeta.join("ember-chess")).unwrap();
        std::fs::create_dir_all(carpeta.join("pixel-harbor")).unwrap();

        let descargas = vec![
            descarga(1, "ember-chess", Estado::Instalada),
            // Instalada en la cola, pero su carpeta ya no existe.
            descarga(2, "lantern-keep", Estado::Instalada),
            // Existe la carpeta, pero la descarga no está instalada.
            descarga(3, "pixel-harbor", Estado::Descargada),
        ];

        let juegos = juegos_instalados(&descargas, Some(&carpeta), sin_titulos);
        let slugs: Vec<&str> = juegos.iter().map(|j| j.slug.as_str()).collect();
        assert_eq!(slugs, vec!["ember-chess"]);
        assert_eq!(juegos[0].ruta, carpeta.join("ember-chess"));
    }

    #[test]
    fn usa_el_titulo_del_catalogo_y_el_identificador_si_no_lo_conoce() {
        let dir = tempfile::tempdir().unwrap();
        let carpeta = dir.path().join("games");
        std::fs::create_dir_all(carpeta.join("ember-chess")).unwrap();
        std::fs::create_dir_all(carpeta.join("retirado")).unwrap();

        let descargas = vec![
            descarga(1, "ember-chess", Estado::Instalada),
            descarga(2, "retirado", Estado::Instalada),
        ];
        let titulo = |slug: &str| (slug == "ember-chess").then(|| "Ajedrez Ember".to_owned());

        let juegos = juegos_instalados(&descargas, Some(&carpeta), titulo);
        assert_eq!(juegos[0].titulo, "Ajedrez Ember");
        assert_eq!(juegos[1].titulo, "retirado");
    }

    #[test]
    fn sin_carpeta_de_instalacion_no_hay_juegos() {
        let descargas = vec![descarga(1, "ember-chess", Estado::Instalada)];
        assert!(juegos_instalados(&descargas, None, sin_titulos).is_empty());
    }

    #[test]
    fn un_juego_con_varias_descargas_aparece_una_sola_vez() {
        let dir = tempfile::tempdir().unwrap();
        let carpeta = dir.path().join("games");
        std::fs::create_dir_all(carpeta.join("ember-chess")).unwrap();

        let descargas = vec![
            descarga(1, "ember-chess", Estado::Instalada),
            descarga(2, "ember-chess", Estado::Instalada),
        ];

        let juegos = juegos_instalados(&descargas, Some(&carpeta), sin_titulos);
        assert_eq!(juegos.len(), 1);
    }
}
