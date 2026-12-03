//! Pruebas de descargas: transporte HTTP reanudable, redirecciones y encolado autorizado.
//! Usa un servidor HTTP simulado en 127.0.0.1 (solo para pruebas; producción exige https).

use ed25519_dalek::SigningKey;
use launcher_core::authorization::Denegacion;
use launcher_core::catalog::Catalogo;
use launcher_core::downloads::cola::{encolar_autorizado, Cola, ErrorEncolado, Estado};
use launcher_core::downloads::http::{self, Control, ErrorHttp, Interrupcion, Politica, Resultado};
use launcher_core::signing::ClaveDeConfianza;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

const INDICE_FIRMADO: &str = include_str!("../../../fixtures/indice-prueba.firmado.json");
const URL_EMBER: &str = "https://descargas.brasa.example/ember-chess-3.2.0-linux.tar.gz";

fn cuerpo(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i % 251) as u8).collect()
}

fn politica_de_prueba() -> Politica {
    Politica {
        dominios: vec!["127.0.0.1".to_owned()],
        esquemas: vec!["http".to_owned()],
    }
}

/// Sirve un cuerpo fijo; con `rangos` activo responde 206 o 416 según la cabecera Range.
struct Servidor {
    cuerpo: Vec<u8>,
    rangos: bool,
}

impl Respond for Servidor {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let total = self.cuerpo.len();
        let rango = req
            .headers
            .get("range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("bytes="))
            .and_then(|v| v.strip_suffix('-'))
            .and_then(|v| v.parse::<usize>().ok());
        match (self.rangos, rango) {
            (true, Some(desde)) if desde >= total => ResponseTemplate::new(416),
            (true, Some(desde)) => ResponseTemplate::new(206)
                .insert_header(
                    "content-range",
                    format!("bytes {desde}-{}/{total}", total - 1),
                )
                .set_body_bytes(self.cuerpo[desde..].to_vec()),
            _ => ResponseTemplate::new(200).set_body_bytes(self.cuerpo.clone()),
        }
    }
}

async fn servidor_con(cuerpo_bytes: Vec<u8>, rangos: bool) -> MockServer {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/archivo.bin"))
        .respond_with(Servidor {
            cuerpo: cuerpo_bytes,
            rangos,
        })
        .mount(&servidor)
        .await;
    servidor
}

#[tokio::test]
async fn una_descarga_completa_escribe_el_archivo() {
    let datos = cuerpo(10_000);
    let servidor = servidor_con(datos.clone(), true).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    let r = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert_eq!(
        r,
        Resultado::Completa {
            bytes: datos.len() as u64,
            etag: None
        }
    );
    assert_eq!(std::fs::read(&parcial).unwrap(), datos);
}

#[tokio::test]
async fn reanuda_desde_el_archivo_parcial_con_range() {
    let datos = cuerpo(10_000);
    let servidor = servidor_con(datos.clone(), true).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    std::fs::write(&parcial, &datos[..4_000]).unwrap();
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    let r = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert!(matches!(r, Resultado::Completa { bytes: 10_000, .. }));
    assert_eq!(std::fs::read(&parcial).unwrap(), datos);
}

#[tokio::test]
async fn un_servidor_sin_rangos_reinicia_sin_mezclar_datos() {
    let datos = cuerpo(10_000);
    let servidor = servidor_con(datos.clone(), false).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    std::fs::write(&parcial, &datos[..4_000]).unwrap();
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(&parcial).unwrap(), datos);
}

#[tokio::test]
async fn un_rango_no_valido_reinicia_una_vez() {
    let datos = cuerpo(10_000);
    let servidor = servidor_con(datos.clone(), true).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    // Parcial mayor que el archivo real: el servidor responde 416.
    std::fs::write(&parcial, cuerpo(20_000)).unwrap();
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    let r = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap();

    assert!(matches!(r, Resultado::Completa { bytes: 10_000, .. }));
    assert_eq!(std::fs::read(&parcial).unwrap(), datos);
}

#[tokio::test]
async fn pausar_en_curso_conserva_los_bytes_y_reanudar_completa() {
    let datos = cuerpo(2 * 1024 * 1024);
    let servidor = servidor_con(datos.clone(), true).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    let control = Control::nuevo();
    let r = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &control,
        |bytes, _| {
            if bytes > 0 {
                control.pedir_pausa();
            }
        },
    )
    .await
    .unwrap();

    let bytes_pausa = match r {
        Resultado::Interrumpida {
            bytes,
            motivo: Interrupcion::Pausa,
            ..
        } => bytes,
        otro => panic!("se esperaba pausa, llegó {otro:?}"),
    };
    assert!(bytes_pausa > 0 && bytes_pausa < datos.len() as u64);
    assert_eq!(std::fs::metadata(&parcial).unwrap().len(), bytes_pausa);

    let r2 = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap();
    assert!(matches!(r2, Resultado::Completa { .. }));
    assert_eq!(std::fs::read(&parcial).unwrap(), datos);
}

#[tokio::test]
async fn cancelar_en_curso_se_reporta_como_cancelacion() {
    let datos = cuerpo(2 * 1024 * 1024);
    let servidor = servidor_con(datos, true).await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/archivo.bin", servidor.uri());

    let control = Control::nuevo();
    let r = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &control,
        |bytes, _| {
            if bytes > 0 {
                control.cancelar();
            }
        },
    )
    .await
    .unwrap();

    assert!(matches!(
        r,
        Resultado::Interrumpida {
            motivo: Interrupcion::Cancelacion,
            ..
        }
    ));
}

#[tokio::test]
async fn una_redireccion_a_un_dominio_no_autorizado_se_rechaza() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/salto"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("location", "http://evil.example/archivo.bin"),
        )
        .mount(&servidor)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();
    let url = format!("{}/salto", servidor.uri());

    let error = http::descargar(
        &cliente,
        &url,
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap_err();

    assert_eq!(error, ErrorHttp::RedireccionNoPermitida);
    assert!(
        !parcial.exists(),
        "no debe escribirse nada si se rechaza la redirección"
    );
}

#[tokio::test]
async fn una_url_fuera_de_la_politica_no_llega_a_pedirse() {
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();

    let error = http::descargar(
        &cliente,
        "http://evil.example/archivo.bin",
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap_err();

    assert!(matches!(error, ErrorHttp::UrlNoPermitida(_)));
}

#[tokio::test]
async fn un_error_del_servidor_se_informa_con_su_codigo() {
    let servidor = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&servidor)
        .await;
    let dir = tempfile::tempdir().unwrap();
    let parcial = dir.path().join("juego.part");
    let politica = politica_de_prueba();
    let cliente = http::cliente(&politica).unwrap();

    let error = http::descargar(
        &cliente,
        &format!("{}/x", servidor.uri()),
        &parcial,
        &politica,
        None,
        &Control::nuevo(),
        |_, _| {},
    )
    .await
    .unwrap_err();

    assert_eq!(error, ErrorHttp::Estado(503));
}

// ---------- Encolado autorizado con el catálogo real de fixtures ----------

fn catalogo_de_prueba() -> Catalogo {
    let clave = SigningKey::from_bytes(&[7u8; 32]);
    let claves = vec![ClaveDeConfianza {
        key_id: "clave-prueba".to_owned(),
        clave_publica: clave.verifying_key().to_bytes(),
    }];
    let mut catalogo = Catalogo::nuevo();
    catalogo
        .aplicar(INDICE_FIRMADO, &claves)
        .expect("el índice de prueba debe aplicarse");
    catalogo
}

#[test]
fn encolar_un_archivo_autorizado_crea_la_descarga() {
    let catalogo = catalogo_de_prueba();
    let mut cola = Cola::nueva(2).unwrap();
    let id = encolar_autorizado(
        &mut cola,
        &catalogo,
        "ember-chess",
        "brasa-servidor",
        URL_EMBER,
        "ember.part".into(),
    )
    .unwrap();
    assert_eq!(cola.get(id).unwrap().estado, Estado::EnCola);
}

#[test]
fn no_se_encola_un_juego_retirado() {
    let catalogo = catalogo_de_prueba();
    let mut cola = Cola::nueva(2).unwrap();
    let error = encolar_autorizado(
        &mut cola,
        &catalogo,
        "rail-sim-classic",
        "mareas-repo",
        "https://repo.mareas.example/rail-sim-classic-1.0.0-windows.zip",
        "rail.part".into(),
    )
    .unwrap_err();
    assert_eq!(
        error,
        ErrorEncolado::NoAutorizado(Denegacion::AutorizacionRevocada)
    );
    assert!(cola.descargas().is_empty());
}

#[test]
fn no_se_encola_una_url_que_no_figura_en_el_indice() {
    let catalogo = catalogo_de_prueba();
    let mut cola = Cola::nueva(2).unwrap();
    let error = encolar_autorizado(
        &mut cola,
        &catalogo,
        "ember-chess",
        "brasa-servidor",
        "https://descargas.brasa.example/otro-archivo.tar.gz",
        "otro.part".into(),
    )
    .unwrap_err();
    assert_eq!(error, ErrorEncolado::ArchivoDesconocido);
}
