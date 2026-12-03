# Instrucciones para agentes: going-merry

Launcher de escritorio para videojuegos con distribución autorizada, al estilo de Steam, GOG o Heroic. Solo se distribuyen juegos cuyo titular lo permita: propios, freeware, open source o con acuerdo con el editor. Textos de interfaz, errores y comentarios en español. Identificadores de código en inglés.

Antes de cambiar nada, lee `docs/authorizations.md` (cómo se autoriza una fuente y qué pasa al revocarla) y compara lo que dice el código con lo que dice este archivo. El estado del proyecto cambia más deprisa que este documento, así que verifica el código, no la memoria.

## Arquitectura

- **`crates/core` (`launcher-core`):** toda la lógica de negocio: firma, índice, autorizaciones, catálogo, cola de descargas, transporte HTTP, persistencia, verificación e instalación. **No depende de Tauri.**
- **`crates/app` (`launcher-app`):** adaptador Tauri 2. Solo traduce IPC. **No contiene reglas de negocio.** Si una regla aparece aquí, muévela a `core`.
- **`crates/catalog-tools`:** herramienta de firma del administrador (`keygen`, `clave-publica`, `validar`, `firmar`). No se distribuye con la app.
- **`ui/`:** Vite + React 19 + TypeScript estricto, React Router con `createHashRouter`, Zustand, Vitest y Testing Library.

### Capa de servicios de la interfaz

Los componentes **nunca** llaman a `invoke` directamente. Cada dominio tiene un servicio en `ui/src/services/` con este patrón:

- Si `"__TAURI_INTERNALS__" in window`, llama al comando.
- Si no, usa datos simulados de `services/mocks/data.ts`.

No conviertas datos simulados en reales sin conectar antes el backend correspondiente. Si una acción no hace nada, no la dejes con aspecto de funcionar: muestra el motivo, como ya hace la ficha del juego.

## Reglas de autorización (no negociables)

- Toda descarga pasa por `authorization::comprobar` o `Catalogo::comprobar`.
- Las URLs deben ser `https` y su host debe estar en `allowed_domains` de la fuente. Se aplica también a cada redirección y a los trackers.
- Los magnet links que añadan trackers no declarados se rechazan.
- La subida (seeding) de BitTorrent está desactivada en el MVP. DHT y PEX están permitidos.
- Revocar bloquea descargas nuevas y actualizaciones. **Nunca borra copias instaladas**: la desinstalación es decisión del usuario.
- Las descargas en curso de una fuente revocada se detienen y conservan sus datos parciales.
- El índice firmado usa Ed25519 y formato versión 1. Los campos desconocidos se rechazan (`deny_unknown_fields`). Los hashes son en minúsculas.

## Verificación

Antes de dar algo por hecho, ejecuta lo siguiente. Si no puedes ejecutarlo, dilo explícitamente en lugar de afirmar que pasa.

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && npx tsc --noEmit && npx vitest run && npm run build
```

- El CI (`.github/workflows/ci.yml`) corre en Ubuntu y Windows.
- Versión mínima de Rust: 1.92 (`rust-version` y `rust-toolchain.toml`).
- En Windows hacen falta las Visual Studio Build Tools con «Desarrollo para el escritorio con C++» y el toolchain `stable-msvc`.

Para comprobar la interfaz en Linux: instala WebKitGTK 4.1, ejecuta `cd ui && npm run build`, compila con `cargo build -p launcher-app --features tauri/custom-protocol` y arranca el binario con `DISPLAY` apuntando a Xvfb. Una captura con `import -window root` permite revisar la pantalla.

**Nunca escribas «tests pasan» si no los has ejecutado.** Distingue entre lo compilado, lo probado y lo revisado solo por lectura.

## Dependencias y entorno

- Si el entorno no tiene red o las instalaciones están desactivadas, no intentes instalar paquetes ni crates. Trabaja con lo que haya y di qué no has podido comprobar.
- `Cargo.lock` debe ir en el mismo commit que cualquier dependencia nueva. Si añades una crate sin compilar, avisa de que el lockfile está pendiente.
- Para dependencias nuevas, verifica la API de la versión exacta antes de escribir código. Fija la versión cuando la API cambie entre versiones mayores (por ejemplo, `librqbit`).

## Flujo de trabajo

- Haz cambios pequeños y verificables. Ejecuta las comprobaciones después de cada bloque.
- No añadas funcionalidades que no estén en el plan. Si falta algo, pregunta antes de inventarlo.
- Las decisiones legales o de producto se dejan explícitas en `docs/authorizations.md`, en lugar de asumirlas. Por ejemplo, la carpeta de instalación aún no está decidida (sección 8).
- No hagas commit ni push sin que el usuario lo pida. Trabaja en una rama nueva, no en `main`.
- Los commits llevan el mensaje en español, sin etiquetas de estado tipo «WIP», y estas dos líneas al final:
  ```
  Co-Authored-By: Claude Haiku 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01Pp7qusJ8KAxUv3BaoGVyMS
  ```
- Los PR llevan al final la línea `🤖 Generated with [Claude Code](https://claude.com/claude-code)`.

## Dónde mirar el estado

- Plan completo de 11 secciones (arquitectura, estructura, diagramas, modelo de datos, pantallas, fases, dependencias, MVP, riesgos e implementación): **no está en el repositorio**. Pide al usuario la versión vigente si la necesitas.
- Pendientes conocidos y limitaciones: el usuario los mantiene en el documento de estado.
- Traspaso entre sesiones: `docs/pendientes.md` recoge lo hecho, lo verificado y lo pendiente de la rama actual. Si trabajas en una tarea, comprueba el código antes de asumir que algo está hecho o pendiente.

## Trampas conocidas

- **Índices de prueba:** `fixtures/indice-prueba*.json` solo se cargan en `debug`. En `release` la lista de claves de confianza está vacía, así que no hay catálogo. No embebas la clave de prueba en un build de producción.
- **Revocación en caliente:** `catalogo_aplicar` revisa las descargas no terminadas (`Gestor::revisar_autorizaciones`). Falta la fuente de índices nuevos: nada descarga ni comprueba índices todavía, así que solo se aplica si alguien llama al comando.
- **Pausa en BitTorrent y HTTP:** la pausa se detecta al llegar al siguiente trozo, así que un servidor silencioso retrasa la pausa.
- **Persistencia:** la cola SQLite se restaura al arrancar con las descargas en curso como pausadas. No cambies el esquema sin migración.
- **Verificación SHA-256:** un archivo que no coincide con su hash se borra, porque reanudarlo no serviría. Esto es intencionado.
