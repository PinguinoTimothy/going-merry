//! Herramienta de firma del catálogo. La usa el administrador fuera de la app.
//!
//! Comandos:
//!   catalog-tools keygen <semilla-salida>
//!   catalog-tools clave-publica <semilla>
//!   catalog-tools validar <payload.json>
//!   catalog-tools firmar <payload.json> <semilla> <key_id> <sobre-salida.json>
//!
//! La semilla privada no debe guardarse en el mismo equipo que el repositorio
//! ni en CI. Este programa nunca la imprime ni la envía a ningún sitio.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use ed25519_dalek::SigningKey;
use launcher_core::{index, signing};

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match argumentos
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["keygen", salida] => generar_clave(Path::new(salida)),
        ["clave-publica", semilla] => clave_publica(Path::new(semilla)),
        ["validar", payload] => validar(Path::new(payload)),
        ["firmar", payload, semilla, key_id, salida] => firmar(
            Path::new(payload),
            Path::new(semilla),
            key_id,
            Path::new(salida),
        ),
        _ => Err(uso()),
    };

    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(mensaje) => {
            eprintln!("error: {mensaje}");
            ExitCode::FAILURE
        }
    }
}

fn uso() -> String {
    [
        "uso:",
        "  catalog-tools keygen <semilla-salida>",
        "  catalog-tools clave-publica <semilla>",
        "  catalog-tools validar <payload.json>",
        "  catalog-tools firmar <payload.json> <semilla> <key_id> <sobre-salida.json>",
    ]
    .join("\n")
}

fn generar_clave(salida: &Path) -> Result<(), String> {
    if salida.exists() {
        return Err(format!("{} ya existe; no se sobrescribe", salida.display()));
    }
    let mut semilla = [0u8; 32];
    getrandom::fill(&mut semilla).map_err(|e| format!("no se pudo generar aleatoriedad: {e}"))?;

    escribir_privado(salida, &BASE64.encode(semilla))?;
    let publica = SigningKey::from_bytes(&semilla).verifying_key().to_bytes();
    println!("Semilla guardada en {}", salida.display());
    println!(
        "Clave pública (base64, para embeber en la app): {}",
        BASE64.encode(publica)
    );
    Ok(())
}

fn clave_publica(semilla_path: &Path) -> Result<(), String> {
    let clave = leer_clave(semilla_path)?;
    println!("{}", BASE64.encode(clave.verifying_key().to_bytes()));
    Ok(())
}

fn validar(payload_path: &Path) -> Result<(), String> {
    let bytes = fs::read(payload_path).map_err(|e| format!("no se pudo leer el índice: {e}"))?;
    let indice = index::analizar(&bytes).map_err(|e| format!("índice inválido: {e}"))?;
    println!(
        "Índice válido: secuencia {}, {} fuentes, {} juegos, {} autorizaciones.",
        indice.sequence,
        indice.sources.len(),
        indice.games.len(),
        indice.authorizations.len()
    );
    Ok(())
}

fn firmar(
    payload_path: &Path,
    semilla_path: &Path,
    key_id: &str,
    salida: &Path,
) -> Result<(), String> {
    let bytes = fs::read(payload_path).map_err(|e| format!("no se pudo leer el índice: {e}"))?;
    // Nunca firmamos un índice que no pase la validación.
    index::analizar(&bytes).map_err(|e| format!("índice inválido, no se firma: {e}"))?;

    let clave = leer_clave(semilla_path)?;
    let sobre = signing::firmar(&bytes, &clave, key_id);
    let json = serde_json::to_string_pretty(&sobre).map_err(|e| e.to_string())?;
    fs::write(salida, json + "\n").map_err(|e| format!("no se pudo escribir el sobre: {e}"))?;
    println!("Sobre firmado con '{key_id}' en {}", salida.display());
    Ok(())
}

fn leer_clave(semilla_path: &Path) -> Result<SigningKey, String> {
    let texto =
        fs::read_to_string(semilla_path).map_err(|e| format!("no se pudo leer la semilla: {e}"))?;
    let bytes = BASE64
        .decode(texto.trim())
        .map_err(|_| "la semilla no es base64 válido".to_owned())?;
    let semilla: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "la semilla debe tener 32 bytes".to_owned())?;
    Ok(SigningKey::from_bytes(&semilla))
}

/// Escribe el secreto con permisos restrictivos en Unix.
fn escribir_privado(ruta: &Path, contenido: &str) -> Result<(), String> {
    use std::io::Write;
    let mut opciones = fs::OpenOptions::new();
    opciones.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opciones.mode(0o600);
    }
    let mut archivo = opciones
        .open(ruta)
        .map_err(|e| format!("no se pudo crear {}: {e}", ruta.display()))?;
    archivo
        .write_all(format!("{contenido}\n").as_bytes())
        .map_err(|e| format!("no se pudo escribir la semilla: {e}"))
}
