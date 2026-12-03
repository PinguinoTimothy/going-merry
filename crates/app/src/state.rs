//! Estado compartido de la aplicación y claves de confianza.
//!
//! Las claves de prueba solo existen en compilaciones de depuración. En
//! release la lista de confianza está vacía hasta que exista la clave de
//! producción: así una build de release nunca acepta un catálogo firmado
//! con la semilla de prueba.

use std::sync::{Arc, Mutex};

use launcher_core::catalog::Catalogo;
use launcher_core::downloads::gestor::{Gestor, SIMULTANEAS_POR_DEFECTO};
use launcher_core::downloads::persistencia::Almacen;
use launcher_core::signing::ClaveDeConfianza;

/// Estado compartido entre comandos IPC. Orden de bloqueo: `catalogo`, luego `descargas`, por último `almacen`.
pub struct EstadoApp {
    pub catalogo: Mutex<Catalogo>,
    /// Gestor compartido también con las tareas de descarga en segundo plano.
    pub descargas: Arc<Mutex<Gestor>>,
    /// Base de datos de la cola. `None` si no se pudo abrir: en ese caso no se guarda nada,
    /// para no sobrescribir un archivo que no se entiende.
    pub almacen: Mutex<Option<Almacen>>,
}

impl EstadoApp {
    pub fn nuevo() -> Self {
        Self {
            catalogo: Mutex::new(Catalogo::nuevo()),
            descargas: Arc::new(Mutex::new(
                Gestor::nuevo(SIMULTANEAS_POR_DEFECTO).expect("el límite por defecto es válido"),
            )),
            almacen: Mutex::new(None),
        }
    }
}

/// Claves públicas de confianza embebidas en la aplicación.
#[cfg(debug_assertions)]
pub fn claves_de_confianza() -> Vec<ClaveDeConfianza> {
    // Clave pública de la semilla de PRUEBA [7; 32]. Ver fixtures/LEEME.md.
    const CLAVE_PRUEBA: [u8; 32] = [
        0xea, 0x4a, 0x6c, 0x63, 0xe2, 0x9c, 0x52, 0x0a, 0xbe, 0xf5, 0x50, 0x7b, 0x13, 0x2e, 0xc5,
        0xf9, 0x95, 0x47, 0x76, 0xae, 0xbe, 0xbe, 0x7b, 0x92, 0x42, 0x1e, 0xea, 0x69, 0x14, 0x46,
        0xd2, 0x2c,
    ];
    vec![ClaveDeConfianza {
        key_id: "clave-prueba".to_owned(),
        clave_publica: CLAVE_PRUEBA,
    }]
}

/// En release no hay claves de confianza hasta la clave de producción.
#[cfg(not(debug_assertions))]
pub fn claves_de_confianza() -> Vec<ClaveDeConfianza> {
    Vec::new()
}

/// Índice de desarrollo: solo se compila en depuración.
#[cfg(debug_assertions)]
pub const INDICE_DESARROLLO: &str = include_str!("../../../fixtures/indice-prueba.firmado.json");
