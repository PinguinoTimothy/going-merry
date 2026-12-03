//! Pruebas del gestor de descargas: autorización al encolar y al arrancar,
//! revocación de fuentes, límites, pausa, cancelación y resultados de transferencia.
//! No hace red: el transporte HTTP tiene sus pruebas en `descargas.rs`.

use launcher_core::authorization::Denegacion;
use launcher_core::catalog::Catalogo;
use launcher_core::downloads::cola::{ErrorEncolado, Estado};
use launcher_core::downloads::gestor::{ErrorGestor, Gestor};
use launcher_core::downloads::http::{ErrorHttp, Interrupcion, Resultado};
use launcher_core::signing::ClaveDeConfianza;

use ed25519_dalek::SigningKey;

const INDICE_1: &str = include_str!("../../../fixtures/indice-prueba.firmado.json");
const INDICE_2: &str = include_str!("../../../fixtures/indice-prueba-2.firmado.json");
const ID_CLAVE: &str = "clave-prueba";

fn claves() -> Vec<ClaveDeConfianza> {
    // Misma semilla de prueba que los fixtures firmados (ver fixtures/LEEME.md).
    let clave = SigningKey::from_bytes(&[7; 32]);
    vec![ClaveDeConfianza {
        key_id: ID_CLAVE.to_owned(),
        clave_publica: clave.verifying_key().to_bytes(),
    }]
}

fn catalogo_con_indice_1() -> Catalogo {
    let mut catalogo = Catalogo::nuevo();
    catalogo
        .aplicar(INDICE_1, &claves())
        .expect("el índice 1 de prueba debe ser válido");
    catalogo
}

fn gestor_en(dir: &std::path::Path, simultaneas: usize) -> Gestor {
    let mut gestor = Gestor::nuevo(simultaneas).unwrap();
    gestor.establecer_directorio(dir.to_path_buf());
    gestor
}

#[test]
fn un_juego_retirado_no_se_puede_encolar() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);

    let error = gestor.encolar(&catalogo, "rail-sim-classic").unwrap_err();

    assert_eq!(
        error,
        ErrorGestor::Encolado(ErrorEncolado::NoAutorizado(
            Denegacion::AutorizacionRevocada
        ))
    );
    assert!(gestor.descargas().is_empty());
}

#[test]
fn sin_carpeta_de_descargas_no_se_encola_nada() {
    let catalogo = catalogo_con_indice_1();
    let mut gestor = Gestor::nuevo(2).unwrap();

    assert_eq!(
        gestor.encolar(&catalogo, "ember-chess"),
        Err(ErrorGestor::SinDirectorio)
    );
}

#[test]
fn encolar_un_juego_autorizado_crea_la_descarga_con_su_parcial() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);

    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();

    let descarga = gestor.get(id).unwrap();
    assert_eq!(descarga.estado, Estado::EnCola);
    assert_eq!(descarga.slug, "ember-chess");
    assert_eq!(descarga.parcial, dir.path().join("ember-chess.parcial"));
}

#[test]
fn no_se_encola_dos_veces_el_mismo_juego() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    gestor.encolar(&catalogo, "ember-chess").unwrap();

    assert_eq!(
        gestor.encolar(&catalogo, "ember-chess"),
        Err(ErrorGestor::Duplicada("ember-chess".to_owned()))
    );
}

#[test]
fn un_identificador_con_separadores_no_llega_al_disco() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);

    assert_eq!(
        gestor.encolar(&catalogo, "../fuera"),
        Err(ErrorGestor::NombreInvalido("../fuera".to_owned()))
    );
}

#[test]
fn el_limite_de_simultaneas_se_respeta_al_arrancar() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 1);
    let primera = gestor.encolar(&catalogo, "ember-chess").unwrap();
    let segunda = gestor.encolar(&catalogo, "pixel-harbor").unwrap();

    let arranques = gestor.arrancables(&catalogo);

    assert_eq!(arranques.len(), 1);
    assert_eq!(arranques[0].id, primera);
    assert_eq!(gestor.get(segunda).unwrap().estado, Estado::EnCola);
}

#[test]
fn una_fuente_revocada_detiene_la_cola_y_conserva_los_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "orbital-drift").unwrap();
    std::fs::write(dir.path().join("orbital-drift.parcial"), b"datos").unwrap();

    catalogo
        .aplicar(INDICE_2, &claves())
        .expect("el índice 2 de prueba debe ser válido");
    let arranques = gestor.arrancables(&catalogo);

    assert!(arranques.is_empty(), "no debe arrancar una fuente revocada");
    let descarga = gestor.get(id).unwrap();
    assert_eq!(descarga.estado, Estado::Pausada);
    assert!(descarga
        .error
        .as_deref()
        .unwrap_or_default()
        .contains("revocada"));
    assert_eq!(
        std::fs::read(dir.path().join("orbital-drift.parcial")).unwrap(),
        b"datos",
        "los datos parciales se conservan para que el usuario decida"
    );
}

#[test]
fn reanudar_una_descarga_de_fuente_revocada_se_rechaza() {
    let dir = tempfile::tempdir().unwrap();
    let mut catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "orbital-drift").unwrap();
    catalogo.aplicar(INDICE_2, &claves()).unwrap();
    gestor.arrancables(&catalogo);

    assert_eq!(
        gestor.reanudar(&catalogo, id),
        Err(ErrorGestor::Encolado(ErrorEncolado::NoAutorizado(
            Denegacion::FuenteRevocada
        )))
    );
    assert_eq!(gestor.get(id).unwrap().estado, Estado::Pausada);
}

#[test]
fn pausar_una_descarga_en_cola_y_reanudarla() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();

    gestor.pausar(id).unwrap();
    assert_eq!(gestor.get(id).unwrap().estado, Estado::Pausada);

    gestor.reanudar(&catalogo, id).unwrap();
    assert_eq!(gestor.get(id).unwrap().estado, Estado::EnCola);
}

#[test]
fn cancelar_sin_transferencia_borra_el_parcial() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    let parcial = dir.path().join("ember-chess.parcial");
    std::fs::write(&parcial, b"parcial").unwrap();

    gestor.cancelar(id).unwrap();

    assert_eq!(gestor.get(id).unwrap().estado, Estado::Cancelada);
    assert!(!parcial.exists());
}

#[test]
fn una_descarga_completa_queda_descargada_y_bloquea_un_nuevo_encolado() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    gestor.arrancables(&catalogo);

    gestor.finalizar(
        id,
        Ok(Resultado::Completa {
            bytes: 10,
            etag: Some("\"v1\"".to_owned()),
        }),
    );

    let descarga = gestor.get(id).unwrap();
    assert_eq!(descarga.estado, Estado::Descargada);
    assert_eq!(descarga.bytes_hechos, 10);
    assert_eq!(descarga.etag.as_deref(), Some("\"v1\""));
    assert_eq!(
        gestor.encolar(&catalogo, "ember-chess"),
        Err(ErrorGestor::Duplicada("ember-chess".to_owned()))
    );
}

#[test]
fn un_error_de_red_falla_la_descarga_y_conserva_lo_escrito() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    gestor.arrancables(&catalogo);
    std::fs::write(dir.path().join("ember-chess.parcial"), vec![0u8; 1234]).unwrap();

    gestor.finalizar(id, Err(ErrorHttp::Red("corte de conexión".to_owned())));

    let descarga = gestor.get(id).unwrap();
    assert_eq!(descarga.estado, Estado::Fallida);
    assert_eq!(descarga.bytes_hechos, 1234);
    assert!(descarga
        .error
        .as_deref()
        .unwrap_or_default()
        .contains("corte de conexión"));

    gestor.reintentar(&catalogo, id).unwrap();
    assert_eq!(gestor.get(id).unwrap().estado, Estado::EnCola);
}

#[test]
fn una_pausa_en_curso_deja_la_descarga_pausada_con_sus_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    gestor.arrancables(&catalogo);

    gestor.pausar(id).unwrap();
    gestor.finalizar(
        id,
        Ok(Resultado::Interrumpida {
            bytes: 500,
            motivo: Interrupcion::Pausa,
            etag: None,
        }),
    );

    let descarga = gestor.get(id).unwrap();
    assert_eq!(descarga.estado, Estado::Pausada);
    assert_eq!(descarga.bytes_hechos, 500);
}

#[test]
fn no_se_reanuda_mientras_la_transferencia_sigue_deteniendose() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    gestor.arrancables(&catalogo);
    gestor.pausar(id).unwrap();

    assert_eq!(
        gestor.reanudar(&catalogo, id),
        Err(ErrorGestor::EnDetencion(id)),
        "dos escritores sobre el mismo parcial no deben solaparse"
    );

    gestor.finalizar(
        id,
        Ok(Resultado::Interrumpida {
            bytes: 100,
            motivo: Interrupcion::Pausa,
            etag: None,
        }),
    );
    gestor.reanudar(&catalogo, id).unwrap();
}

#[test]
fn cancelar_en_curso_borra_el_parcial_al_terminar_la_transferencia() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = catalogo_con_indice_1();
    let mut gestor = gestor_en(dir.path(), 2);
    let id = gestor.encolar(&catalogo, "ember-chess").unwrap();
    gestor.arrancables(&catalogo);
    let parcial = dir.path().join("ember-chess.parcial");
    std::fs::write(&parcial, b"escrito").unwrap();

    gestor.cancelar(id).unwrap();
    assert!(
        parcial.exists(),
        "hasta que termine, la transferencia puede estar escribiendo"
    );

    gestor.finalizar(
        id,
        Ok(Resultado::Interrumpida {
            bytes: 7,
            motivo: Interrupcion::Cancelacion,
            etag: None,
        }),
    );
    assert!(!parcial.exists());
    assert_eq!(gestor.get(id).unwrap().estado, Estado::Cancelada);
}

#[test]
fn sin_catalogo_no_se_encola_nada() {
    let dir = tempfile::tempdir().unwrap();
    let catalogo = Catalogo::nuevo();
    let mut gestor = gestor_en(dir.path(), 2);

    assert_eq!(
        gestor.encolar(&catalogo, "ember-chess"),
        Err(ErrorGestor::Encolado(ErrorEncolado::NoAutorizado(
            Denegacion::SinIndice
        )))
    );
}
