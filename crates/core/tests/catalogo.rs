//! Pruebas de integración del núcleo: firma, aplicación de índices,
//! autorizaciones y revocaciones sin reiniciar.
//!
//! La semilla [7; 32] es SOLO de prueba. Nunca debe usarse en producción.

use ed25519_dalek::SigningKey;
use launcher_core::authorization::{Decision, Denegacion, EstadoCatalogo};
use launcher_core::catalog::{Catalogo, ErrorAplicacion, ResultadoAplicacion};
use launcher_core::index::ErrorIndice;
use launcher_core::signing::{self, ClaveDeConfianza, ErrorFirma};
use serde_json::Value;

const INDICE_1: &str = include_str!("../../../fixtures/indice-prueba.json");
const INDICE_2: &str = include_str!("../../../fixtures/indice-prueba-2.json");
const ID_CLAVE: &str = "clave-prueba";

fn clave_de_firma() -> SigningKey {
    SigningKey::from_bytes(&[7u8; 32])
}

fn claves_de_confianza() -> Vec<ClaveDeConfianza> {
    vec![ClaveDeConfianza {
        key_id: ID_CLAVE.to_owned(),
        clave_publica: clave_de_firma().verifying_key().to_bytes(),
    }]
}

/// Firma un JSON de índice y devuelve el sobre serializado.
fn sobre_de(valor: &Value) -> String {
    let payload = serde_json::to_vec(valor).expect("serializar payload");
    let sobre = signing::firmar(&payload, &clave_de_firma(), ID_CLAVE);
    serde_json::to_string(&sobre).expect("serializar sobre")
}

fn sobre_fixture(texto: &str) -> String {
    let valor: Value = serde_json::from_str(texto).expect("fixture válido");
    sobre_de(&valor)
}

fn valor_fixture(texto: &str) -> Value {
    serde_json::from_str(texto).expect("fixture válido")
}

fn catalogo_con_indice_1() -> Catalogo {
    let mut catalogo = Catalogo::nuevo();
    let r = catalogo
        .aplicar(&sobre_fixture(INDICE_1), &claves_de_confianza())
        .expect("el índice 1 debe aplicarse");
    assert_eq!(r, ResultadoAplicacion::Aplicado { secuencia: 1 });
    catalogo
}

fn slugs(catalogo: &Catalogo) -> Vec<String> {
    let mut s: Vec<String> = catalogo
        .juegos_visibles()
        .iter()
        .map(|g| g.slug.clone())
        .collect();
    s.sort();
    s
}

#[test]
fn el_indice_firmado_se_aplica_y_solo_muestra_juegos_autorizados() {
    let catalogo = catalogo_con_indice_1();
    assert_eq!(catalogo.secuencia(), Some(1));
    assert_eq!(
        slugs(&catalogo),
        vec!["ember-chess", "orbital-drift", "pixel-harbor"]
    );
    assert_eq!(
        catalogo.estado("rail-sim-classic"),
        Some(EstadoCatalogo::Retirado)
    );
}

#[test]
fn una_descarga_autorizada_se_permite() {
    let catalogo = catalogo_con_indice_1();
    assert_eq!(
        catalogo.comprobar("ember-chess", "brasa-servidor"),
        Decision::Permitida
    );
    assert_eq!(
        catalogo.comprobar("pixel-harbor", "mareas-repo"),
        Decision::Permitida
    );
}

#[test]
fn un_juego_retirado_no_se_puede_descargar() {
    let catalogo = catalogo_con_indice_1();
    assert_eq!(
        catalogo.comprobar("rail-sim-classic", "mareas-repo"),
        Decision::Denegada(Denegacion::AutorizacionRevocada)
    );
}

#[test]
fn una_fuente_que_no_tiene_autorizacion_no_sirve_el_juego() {
    let catalogo = catalogo_con_indice_1();
    assert_eq!(
        catalogo.comprobar("pixel-harbor", "nebula-tienda"),
        Decision::Denegada(Denegacion::SinAutorizacion)
    );
}

#[test]
fn una_revocacion_se_aplica_sin_reiniciar_el_catalogo() {
    let mut catalogo = catalogo_con_indice_1();
    assert_eq!(
        catalogo.estado("orbital-drift"),
        Some(EstadoCatalogo::Listado)
    );
    assert_eq!(
        catalogo.comprobar("orbital-drift", "nebula-tienda"),
        Decision::Permitida
    );

    let r = catalogo
        .aplicar(&sobre_fixture(INDICE_2), &claves_de_confianza())
        .expect("el índice 2 debe aplicarse");
    assert_eq!(r, ResultadoAplicacion::Aplicado { secuencia: 2 });

    assert_eq!(
        catalogo.estado("orbital-drift"),
        Some(EstadoCatalogo::Retirado)
    );
    assert_eq!(
        catalogo.comprobar("orbital-drift", "nebula-tienda"),
        Decision::Denegada(Denegacion::FuenteRevocada)
    );
    assert_eq!(slugs(&catalogo), vec!["ember-chess", "pixel-harbor"]);
}

#[test]
fn un_indice_antiguo_no_puede_reactivar_una_revocacion() {
    let mut catalogo = catalogo_con_indice_1();
    catalogo
        .aplicar(&sobre_fixture(INDICE_2), &claves_de_confianza())
        .unwrap();

    let error = catalogo
        .aplicar(&sobre_fixture(INDICE_1), &claves_de_confianza())
        .unwrap_err();
    assert_eq!(
        error,
        ErrorAplicacion::SecuenciaAnterior {
            actual: 2,
            recibida: 1
        }
    );
    assert_eq!(catalogo.secuencia(), Some(2));
    assert_eq!(
        catalogo.estado("orbital-drift"),
        Some(EstadoCatalogo::Retirado)
    );
}

#[test]
fn reaplicar_los_mismos_bytes_no_cambia_nada() {
    let mut catalogo = catalogo_con_indice_1();
    let r = catalogo
        .aplicar(&sobre_fixture(INDICE_1), &claves_de_confianza())
        .unwrap();
    assert_eq!(r, ResultadoAplicacion::SinCambios);
}

#[test]
fn un_payload_alterado_se_rechaza_y_el_catalogo_no_cambia() {
    let mut catalogo = catalogo_con_indice_1();
    let mut sobre: Value = serde_json::from_str(&sobre_fixture(INDICE_2)).unwrap();
    // Cambiamos el payload sin volver a firmar.
    let payload_original = sobre["payload"].as_str().unwrap().to_owned();
    let alterado = payload_original.replace("A", "B");
    sobre["payload"] = Value::String(alterado);

    let error = catalogo
        .aplicar(&sobre.to_string(), &claves_de_confianza())
        .unwrap_err();
    assert_eq!(error, ErrorAplicacion::Firma(ErrorFirma::FirmaInvalida));
    assert_eq!(catalogo.secuencia(), Some(1));
}

#[test]
fn una_clave_desconocida_se_rechaza() {
    let mut catalogo = Catalogo::nuevo();
    let error = catalogo.aplicar(&sobre_fixture(INDICE_1), &[]).unwrap_err();
    assert_eq!(
        error,
        ErrorAplicacion::Firma(ErrorFirma::ClaveDesconocida(ID_CLAVE.to_owned()))
    );
}

#[test]
fn una_firma_de_otra_clave_se_rechaza() {
    let otra = SigningKey::from_bytes(&[9u8; 32]);
    let claves = vec![ClaveDeConfianza {
        key_id: ID_CLAVE.to_owned(),
        clave_publica: otra.verifying_key().to_bytes(),
    }];
    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_fixture(INDICE_1), &claves)
        .unwrap_err();
    assert_eq!(error, ErrorAplicacion::Firma(ErrorFirma::FirmaInvalida));
}

#[test]
fn sin_indice_cargado_todo_se_deniega() {
    let catalogo = Catalogo::nuevo();
    assert_eq!(
        catalogo.comprobar("ember-chess", "brasa-servidor"),
        Decision::Denegada(Denegacion::SinIndice)
    );
    assert!(catalogo.juegos_visibles().is_empty());
}

#[test]
fn un_dominio_fuera_de_la_lista_de_la_fuente_se_rechaza() {
    let mut valor = valor_fixture(INDICE_1);
    valor["games"][0]["artifacts"][0]["download_url"] =
        Value::String("https://otro-sitio.example/ember.tar.gz".to_owned());

    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_de(&valor), &claves_de_confianza())
        .unwrap_err();
    assert!(matches!(
        error,
        ErrorAplicacion::Indice(ErrorIndice::UrlNoPermitida(_))
    ));
}

#[test]
fn un_tracker_no_declarado_se_rechaza() {
    let mut valor = valor_fixture(INDICE_1);
    valor["games"][0]["artifacts"][0]["torrent"]["trackers"] =
        serde_json::json!(["https://tracker-pirata.example/announce"]);

    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_de(&valor), &claves_de_confianza())
        .unwrap_err();
    assert!(matches!(
        error,
        ErrorAplicacion::Indice(ErrorIndice::UrlNoPermitida(_))
    ));
}

#[test]
fn un_hash_en_mayusculas_se_rechaza() {
    let mut valor = valor_fixture(INDICE_1);
    let hash = valor["games"][1]["artifacts"][0]["sha256"]
        .as_str()
        .unwrap()
        .to_uppercase();
    valor["games"][1]["artifacts"][0]["sha256"] = Value::String(hash);

    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_de(&valor), &claves_de_confianza())
        .unwrap_err();
    assert!(matches!(
        error,
        ErrorAplicacion::Indice(ErrorIndice::HashInvalido(_))
    ));
}

#[test]
fn un_archivo_sin_autorizacion_de_su_fuente_se_rechaza() {
    let mut valor = valor_fixture(INDICE_1);
    let auths = valor["authorizations"].as_array_mut().unwrap();
    auths.retain(|a| a["game_slug"] != "pixel-harbor");

    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_de(&valor), &claves_de_confianza())
        .unwrap_err();
    assert!(matches!(
        error,
        ErrorAplicacion::Indice(ErrorIndice::ArchivoSinAutorizacion(_))
    ));
}

#[test]
fn un_formato_desconocido_se_rechaza() {
    let mut valor = valor_fixture(INDICE_1);
    valor["format"] = Value::from(99);

    let mut catalogo = Catalogo::nuevo();
    let error = catalogo
        .aplicar(&sobre_de(&valor), &claves_de_confianza())
        .unwrap_err();
    assert_eq!(
        error,
        ErrorAplicacion::Indice(ErrorIndice::FormatoNoSoportado(99))
    );
}

/// El sobre generado por `catalog-tools firmar` debe verificarse con la clave de confianza.
#[test]
fn el_sobre_generado_por_la_herramienta_se_aplica() {
    let sobre = include_str!("../../../fixtures/indice-prueba.firmado.json");
    let mut catalogo = Catalogo::nuevo();
    let r = catalogo
        .aplicar(sobre, &claves_de_confianza())
        .expect("sobre válido");
    assert_eq!(r, ResultadoAplicacion::Aplicado { secuencia: 1 });
    assert_eq!(
        slugs(&catalogo),
        vec!["ember-chess", "orbital-drift", "pixel-harbor"]
    );
}
