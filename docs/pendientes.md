# Estado y pendientes para la siguiente sesión

Documento de traspaso. Su objetivo es que una sesión nueva sepa qué está hecho,
qué está verificado y qué falta, sin depender de la memoria de la anterior.
Verifica siempre el código antes de dar algo por hecho.

## Rama y revisión

- Rama de trabajo: `fase-6-verificacion-instalacion`. Ya fusionada en `main`
  mediante las PR #2 y #3. Los commits posteriores a `4cadea4` se revisan en
  una PR nueva contra `main`.
- Último commit probado en CI: `f669b60`.
- CI (`.github/workflows/ci.yml`) en `ubuntu-24.04` y `windows-latest`:
  `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`,
  `npm ci`, `npm test` y `npm run build`. Todo en verde para `f669b60`.

## Hecho en esta sesión

- **Biblioteca de instalados (rama `biblioteca-instalados`, sin commit).**
  Núcleo: `downloads/biblioteca.rs` con pruebas. Comando `biblioteca_listar`.
  Interfaz: `LibraryPage` sin filtros ni favoritos. Ajustes y ficha del juego
  siguen con datos simulados.

- **Carpeta de instalación.** Núcleo (`downloads/carpeta.rs`): carpeta por
  defecto `%LOCALAPPDATA%\going-merry\games`, comprobación de escritura y
  rechazo de rutas vacías o relativas. Persistencia en la tabla `ajustes`.
  Comandos `ajustes_obtener` y `ajustes_cambiar_carpeta_instalacion`. Pantalla
  de ajustes con campo editable (solo dentro de la app de escritorio).
- **Estado `Instalada`.** Nuevo estado en el núcleo. Se guarda como texto
  `instalada`, sin cambiar el esquema.
- **Instalación automática.** Tras verificar el SHA-256, el juego se extrae en
  la carpeta de instalación y el `.zip` se borra. Si la extracción falla, la
  descarga queda `Fallida` y se conserva el archivo. Pruebas en
  `gestor.rs` (`pruebas_instalacion`).
- **Ficha del juego.** Si la descarga está instalada, muestra el motivo en lugar
  de ofrecer instalar de nuevo.

## Pendientes

Por prioridad aproximada:

1. **Biblioteca (parcial).** La lista de instalados ya es real: el núcleo
   (`downloads/biblioteca.rs`) la deriva de la cola en estado `Instalada` y de
   la carpeta de instalación, y el comando `biblioteca_listar` la expone. La
   pantalla solo muestra título y carpeta. Siguen simulados favoritos, ocultar,
   versiones, tamaño y desinstalar: no tienen backend ni campos en SQLite.
   Compilado y probado en local; falta el CI.
2. **Cancelar durante la extracción (resuelto en código, sin verificar en CI).**
   Cancelar para la extracción y deshace la instalación. Decisión en
   `docs/authorizations.md`, sección 8. Pruebas en `instalacion.rs` y `gestor.rs`.
   Compilado y probado en local; falta el CI.
3. **Prueba de extremo a extremo de la descarga HTTP (resuelto en código, sin
   verificar en CI).** `pruebas_ejecucion_completa` en `gestor.rs` encola con el
   catálogo firmado de prueba, transfiere desde `127.0.0.1` y verifica, extrae e
   instala. La política local la pone la prueba en el `Arranque`; producción no
   cambia. Probado en local.
4. **Zip malicioso completo (resuelto en código, sin verificar en CI).** Pruebas
   en `instalacion.rs` con zips reales: salida de la carpeta tras una entrada
   válida, rutas absolutas y de unidad, y enlaces simbólicos. Comprueban que no
   se escribe fuera y que no queda ningún resto. Probado en local.
5. **Revocación en caliente (parcial).** `catalogo_aplicar` ya aplica la revisión
   de descargas (pausa con motivo, conserva datos). Falta la fuente de índices
   nuevos: la comprobación periódica no existe todavía. Probado en local; falta el CI.
6. **Servicios simulados restantes.** Catálogo, notificaciones, biblioteca y
   ajustes distintos de la carpeta de instalación siguen en `ui/src/services/`
   con datos simulados.
7. **BitTorrent.** El spike con librqbit y su integración siguen pendientes.
8. **Fases 7 a 10.** Biblioteca completa, comprobación de actualizaciones,
   notificaciones, pruebas E2E y empaquetado.

## Cómo continuar

- Antes de tocar nada, lee `docs/authorizations.md` y `docs/threat-model.md`.
  Las dos marcan qué está implementado y qué no.
- Comprueba `git log` y el último estado de CI con
  `gh api repos/PinguinoTimothy/going-merry/commits/<sha>/check-runs`.
- Las comprobaciones locales de `CLAUDE.md` pueden no ejecutarse en el entorno
  de la sesión. Si no se pueden ejecutar, dilo en lugar de afirmar que pasan.
- Cuando una comprobación pase, indica en el commit o la PR qué se ha
  verificado de verdad (CI, prueba local o solo lectura).
