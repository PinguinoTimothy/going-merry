# Plan y estado del proyecto

Documento de contexto para continuar el trabajo. Antes de cambiar nada, verifica
el estado real del repositorio; este texto puede quedar desfasado.

## Proyecto

Launcher de escritorio para videojuegos con distribución autorizada (Steam/GOG/Heroic-like),
solo para juegos cuya distribución esté permitida por su titular: propios, freeware,
open source o con acuerdo con el editor.

Requisitos clave:
- Catálogo con búsqueda por nombre (sin distinguir tildes), género, plataforma y etiqueta.
- Ficha de juego con origen y licencia.
- Descargas por HTTP y BitTorrent, solo desde fuentes autorizadas.
- Pausa, reanudación, progreso y límite de descargas simultáneas.
- Verificación SHA-256 contra hashes firmados.
- Instalación, desinstalación y control de espacio.
- Biblioteca local, historial y comprobación de actualizaciones.
- Retirada inmediata del catálogo si una autorización se revoca.

Plan completo de 11 secciones: arquitectura, estructura, diagramas, modelo de datos,
pantallas, fases, dependencias, MVP, riesgos e implementación. No está en el repositorio.

## Decisiones tomadas por el propietario del producto

1. **BitTorrent entra en el MVP.** Las fuentes publican archivos `.torrent`. Se usa
   librqbit (Rust puro), no libtorrent. Antes de implementarlo hay que hacer un spike.
2. **Alta de fuentes:** la aprueba el administrador de la app. No hay panel de
   administración en el launcher. La firma del índice se hace fuera de la app con `catalog-tools`.
3. **Revocación:** bloquea descargas nuevas y actualizaciones. No borra copias instaladas;
   la decisión de desinstalar es del usuario.
4. **Descargas en curso de una fuente revocada:** se detienen y los datos parciales se
   conservan para que el usuario decida. No se borran.
5. **BitTorrent:** DHT y PEX están permitidos. La subida (seeding) está desactivada en el MVP.
   Solo se usan los trackers declarados en el índice firmado; los magnet links que añadan
   trackers se rechazan.
6. **Cancelar durante la instalación deshace la instalación.** Se borran la carpeta temporal,
   la carpeta del juego si ya estaba colocada, y el archivo descargado. Nunca queda un juego
   instalado con la descarga cancelada. (`docs/authorizations.md`, sección 8.)
7. **Transferencias ya terminadas al revocar:** si una descarga ha recibido todos sus bytes
   antes de la revocación, se verifica e instala. La revocación detiene lo que aún no ha
   llegado. (`docs/authorizations.md`, sección 5.)
8. **La biblioteca muestra solo juegos instalados por ahora.** Favoritos, ocultar, versiones,
   tamaño y desinstalar desde la biblioteca quedan pendientes de backend.

## Arquitectura y convenciones

- **Workspace Cargo** en `crates/`:
  - `core` (`launcher-core`): toda la lógica de negocio, sin dependencia de Tauri.
  - `app` (`launcher-app`): adaptador Tauri 2. Solo traduce IPC; no contiene reglas de negocio.
  - `catalog-tools`: herramienta de firma del administrador. No se distribuye con la app.
- **Frontend** en `ui/`: Vite + React 19 + TypeScript estricto, React Router con
  `createHashRouter`, Zustand, Vitest + Testing Library.
- **Capa de servicios** (`ui/src/services/`): la interfaz nunca llama a `invoke` directamente
  desde componentes. Si `"__TAURI_INTERNALS__" in window`, llama al comando; si no, usa datos
  simulados (`services/mocks/data.ts`). Mantén ese patrón para cada dominio que conectes.
- **Identificadores de código** en inglés. **Textos de interfaz, mensajes de error y
  comentarios** en español.
- **Formato del índice:** sobre `{key_id, payload, signature}` en base64, firma Ed25519 sobre
  los bytes exactos del payload. Versión de formato 1. Campos desconocidos se rechazan
  (`deny_unknown_fields`).
- **Política de autorización:** toda descarga pasa por `authorization::comprobar` /
  `Catalogo::comprobar`. Las URLs de descarga deben ser https y su host debe estar en
  `allowed_domains` de la fuente. Lo mismo aplica a los trackers.
- **Persistencia:** SQLite (`rusqlite`) en `downloads/persistencia.rs`. No cambiar el esquema
  sin migración.
- **Errores:** `thiserror` en el núcleo, mensajes de usuario en español.
- **Lints:** `cargo clippy --workspace --all-targets -- -D warnings` y
  `cargo fmt --all -- --check` deben pasar. Los tests deben pasar.

## Estado actual

### Hecho
- **Workspace y CI:** `.github/workflows/ci.yml` (Ubuntu y Windows). Rust mínimo 1.92.
  Icono `crates/app/icons/icon.ico`.
- **Núcleo, firma e índice** (`signing.rs`, `index.rs`): verificación Ed25519, validación
  estructural y de referencias, dominios y hashes.
- **Autorizaciones y catálogo** (`authorization.rs`, `catalog.rs`): aplicación atómica de
  índices, anti-rollback, estado listado/retirado.
- **Cola de descargas** (`downloads/cola.rs`): máquina de estados pura con límite de
  simultáneas. `encolar_autorizado` exige autorización y que la URL figure en el índice.
- **Transporte HTTP** (`downloads/http.rs`): reanudación con `Range` y `If-Range`, reinicio si
  no hay soporte de rangos, pausa y cancelación entre trozos, validación de cada redirección.
- **Persistencia SQLite:** la cola sobrevive a reinicios. Al arrancar, las descargas en curso
  quedan pausadas.
- **Verificación, extracción e instalación** (fase 6): SHA-256 en streaming; extracción con
  rechazo de rutas que salen del destino y de enlaces simbólicos; instalación en carpeta
  temporal y renombrado atómico; cancelación durante la instalación que la deshace;
  desinstalación en el núcleo.
- **Comandos IPC:** `ping`, `catalogo_listar`, `catalogo_obtener`, `catalogo_aplicar`,
  `descargas_listar`, `descargas_encolar`, `descargas_pausar`, `descargas_reanudar`,
  `descargas_cancelar`, `descargas_reintentar`, `ajustes_obtener`,
  `ajustes_cambiar_carpeta_instalacion`, `biblioteca_listar`. Los cambios de descargas se
  emiten con el evento `descargas-cambio`.
- **Interfaz conectada:** el catálogo y las descargas leen y escriben a través de `invoke`
  dentro de Tauri. La biblioteca muestra los juegos instalados reales. La carpeta de
  instalación se elige en ajustes.
- **Revocación en caliente (núcleo y comando):** `Gestor::revisar_autorizaciones` pausa con
  motivo las descargas en cola o en curso de una fuente revocada, conserva sus datos y no toca
  las instaladas. `catalogo_aplicar` la ejecuta tras aplicar un índice nuevo y emite los cambios.
- **Documentación de amenazas:** `docs/threat-model.md`, `docs/authorizations.md`,
  `docs/pendientes.md`.
- **Herramienta de firma** (`catalog-tools`): `keygen`, `clave-publica`, `validar`, `firmar`.

### Verificado con herramientas de compilación
- Interfaz: `tsc` sin errores, `vitest` (49 pruebas) y build correctos.
- Núcleo y app: las pruebas anteriores a la sesión del 3 de diciembre pasaron en CI.

### Verificado en local con compilación real
Toolchain: `rustc 1.100.1` (conda-forge). CI usa 1.92, así que el CI sigue siendo la
referencia final. Lo siguiente pasó localmente:
- `cargo test -p launcher-core`: 65 unitarias, 17 de catálogo, 12 de descargas y 16 de gestor.
- `cargo test -p launcher-app`: 4 pruebas. `cargo test -p catalog-tools`: sin errores.
- `cargo clippy -D warnings` en `launcher-core`, `launcher-app` y `catalog-tools`: sin avisos.
- `cargo fmt --all -- --check`: correcto.

Al compilar aparecieron dos fallos en el código escrito sin compilar. Se corrigieron:
- La prueba del enlace simbólico no detectaba nada: `zip::unix_permissions` descarta los bits
  de tipo. Ahora usa `add_symlink`.
- Una constante de prueba sin usar bloqueaba `clippy`.

Pruebas añadidas en esta sesión y verificadas en local: `biblioteca::*`, las pruebas de
cancelación y zip malicioso de `instalacion`, `cancelar_antes_de_extraer...`,
`pruebas_ejecucion_completa` (2) y `pruebas_revocacion` (4).

Pendiente: ejecutar el CI sobre la rama, porque la verificación local usa un toolchain distinto.

### No hecho (en este orden de prioridad)
1. **Verificar en CI** la rama `biblioteca-instalados` (ya compilada y probada en local).
2. **Spike de BitTorrent con librqbit** (en curso, rama `bittorrent-spike`, sin commit).
   Hecho: versión fijada (`=9.1.0`) con API verificada en el código fuente; sin subida;
   sin trackers globales; verificación de `.torrent` (SHA-256, infohash, trackers
   declarados), con 5 pruebas en verde; decisiones en `docs/authorizations.md`.
   Pendiente: la prueba de sesión necesita sockets IPv6 (no disponibles en el
   contenedor de la sesión; el CI debe confirmarla); reanudar tras reinicio;
   transferencia real de extremo a extremo; compilación en Windows MSVC (solo CI).
3. **Biblioteca completa:** favoritos, ocultar, versiones instaladas, tamaño en disco,
   desinstalar desde la biblioteca y la ficha (requiere campos en SQLite con migración).
4. **Fuente de índices nuevos:** descarga del índice desde servidor y comprobación periódica.
   Sin ella, la revocación en caliente solo llega si alguien llama al comando.
5. **Clave de producción:** generar con `catalog-tools keygen` y embeberla en `state.rs`.
   Mientras tanto, en `release` no hay catálogo.
6. **Servicios simulados restantes:** notificaciones y ajustes distintos de la carpeta de
   instalación. Antes de conectarlos, decidir qué notifica la app y dónde se guarda.
7. **Fases 7 a 10:** actualizaciones, notificaciones y registro de errores persistentes,
   pruebas E2E y empaquetado. Requiere el plan completo de 11 secciones.

### Limitaciones conocidas
- La pausa se detecta al llegar al siguiente trozo, así que un servidor que se queda en
  silencio retrasa la pausa.
- La biblioteca calcula la carpeta de cada juego con la carpeta de instalación actual. Si el
  usuario cambia esa carpeta, los juegos instalados antes dejan de aparecer. Guardar la ruta
  exacta exige cambiar el esquema.
- Las portadas usan un color derivado del identificador, porque el índice no contiene imágenes.
- Las transferencias ya terminadas al revocar se instalan (decisión 7).

## Cómo verificar antes de dar algo por hecho

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cd ui && npx tsc --noEmit && npx vitest run && npm run build
```

Si no puedes ejecutar una de estas comprobaciones, dilo explícitamente en lugar de afirmar que
pasa. Distingue entre lo compilado, lo probado y lo revisado solo por lectura.

En Windows hacen falta las Visual Studio Build Tools con «Desarrollo para el escritorio con
C++», y Rust con el toolchain `stable-msvc`.

## Forma de trabajar

- Haz cambios pequeños y verificables. Ejecuta las comprobaciones después de cada bloque.
- No añadas funcionalidades que no estén en el plan. Si algo falta, pregunta antes de inventarlo.
- No conviertas datos simulados en reales sin conectar el backend correspondiente, y no dejes
  botones que parezcan funcionar cuando no hacen nada: muestra el motivo.
- Las decisiones legales o de producto se dejan explícitas en `docs/authorizations.md`.
- No hagas commit ni push sin que el usuario lo pida. Trabaja en una rama nueva, no en `main`.
- Empieza por el punto 1 de «No hecho».
