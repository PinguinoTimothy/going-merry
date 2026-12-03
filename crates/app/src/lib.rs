//! Adaptador Tauri. Traduce IPC a llamadas del núcleo.
//! No contiene lógica de negocio.

pub mod commands;
pub mod state;

use tauri::Manager;

/// Inicializa el registro estructurado. Se llama una sola vez al arrancar.
pub fn init_logging() {
    use tracing_subscriber::{fmt, EnvFilter};

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).with_target(true).try_init();
}

/// Carga el índice de desarrollo en depuración. En release no hace nada.
fn cargar_indice_de_desarrollo(app: &tauri::App) {
    #[cfg(debug_assertions)]
    {
        let estado = app.state::<state::EstadoApp>();
        let mut catalogo = match estado.catalogo.lock() {
            Ok(c) => c,
            Err(_) => {
                tracing::error!("no se pudo bloquear el catálogo al arrancar");
                return;
            }
        };
        match catalogo.aplicar(state::INDICE_DESARROLLO, &state::claves_de_confianza()) {
            Ok(r) => tracing::info!(resultado = ?r, "índice de desarrollo aplicado"),
            Err(e) => tracing::error!(error = %e, "índice de desarrollo rechazado"),
        }
    }
    #[cfg(not(debug_assertions))]
    {
        let _ = app;
        tracing::info!(
            "compilación de release: sin catálogo hasta disponer de la clave de producción"
        );
    }
}

/// Configura las descargas: carpeta de archivos parciales y cola restaurada de la base de datos.
/// Si la base de datos no se puede abrir, la cola empieza vacía y no se guarda nada.
fn configurar_descargas(app: &tauri::App) {
    let datos = match app.path().app_data_dir() {
        Ok(dir) => dir,
        Err(error) => {
            tracing::error!(error = %error, "no se pudo localizar la carpeta de datos");
            return;
        }
    };
    let directorio = datos.join("descargas");
    if let Err(error) = std::fs::create_dir_all(&directorio) {
        tracing::error!(error = %error, "no se pudo crear la carpeta de descargas");
        return;
    }

    let restaurado =
        launcher_core::downloads::persistencia::Almacen::abrir(&datos.join("descargas.sqlite"))
            .and_then(|almacen| {
                let gestor = launcher_core::downloads::gestor::Gestor::restaurar(
                    &almacen,
                    launcher_core::downloads::gestor::SIMULTANEAS_POR_DEFECTO,
                )?;
                Ok((gestor, almacen))
            });

    let (mut gestor, almacen) = match restaurado {
        Ok((gestor, almacen)) => (gestor, Some(almacen)),
        Err(error) => {
            tracing::error!(error = %error, "no se pudo abrir la base de datos de descargas; la cola no se guardará");
            let gestor = launcher_core::downloads::gestor::Gestor::nuevo(
                launcher_core::downloads::gestor::SIMULTANEAS_POR_DEFECTO,
            )
            .expect("el límite por defecto es válido");
            (gestor, None)
        }
    };
    gestor.establecer_directorio(directorio);
    let elegida = almacen
        .as_ref()
        .and_then(|almacen| almacen.carpeta_instalacion().ok().flatten());
    gestor.establecer_carpeta_instalacion(launcher_core::downloads::carpeta::carpeta_efectiva(
        elegida,
        commands::ajustes::carpeta_por_defecto_del_sistema(),
    ));

    let estado = app.state::<state::EstadoApp>();
    *launcher_core::downloads::gestor::bloquear(&estado.descargas) = gestor;
    // Bloqueo en una variable local: así el guardia vive lo justo y no queda
    // como expresión final del bloque, donde el borrow de `estado` daría error.
    let mut guardia = estado.almacen.lock().unwrap_or_else(|e| e.into_inner());
    *guardia = almacen;
}

/// Punto de entrada compartido por el binario de escritorio.
pub fn run() {
    init_logging();
    tracing::info!("arrancando launcher");

    tauri::Builder::default()
        .manage(state::EstadoApp::nuevo())
        .setup(|app| {
            configurar_descargas(app);
            cargar_indice_de_desarrollo(app);
            // Va después de cargar el catálogo: sin él, toda descarga parecería no autorizada.
            commands::descargas::arrancar_pendientes(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::catalogo::catalogo_listar,
            commands::catalogo::catalogo_obtener,
            commands::catalogo::catalogo_aplicar,
            commands::descargas::descargas_listar,
            commands::descargas::descargas_encolar,
            commands::descargas::descargas_pausar,
            commands::descargas::descargas_reanudar,
            commands::descargas::descargas_cancelar,
            commands::descargas::descargas_reintentar,
            commands::ajustes::ajustes_obtener,
            commands::ajustes::ajustes_cambiar_carpeta_instalacion,
            commands::biblioteca::biblioteca_listar,
        ])
        .run(tauri::generate_context!())
        .expect("error al arrancar la aplicación Tauri");
}
