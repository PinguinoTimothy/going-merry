# Modelo de amenazas

Este documento describe qué protege el launcher, frente a quién, y qué está
implementado hoy. Cada mitigación indica su estado: **implementada** (con
pruebas en el código) o **pendiente** (todavía no existe). No se afirma nada
que el código no respalde.

Nota de estado: las pruebas de la fase 6 (verificación SHA-256, extracción,
instalación y espacio en disco) pasan con `cargo test --workspace` en Windows
(MSVC). Las de integración de cola, descargas y catálogo también pasan. Lo que
sigue pendiente se marca en cada amenaza.

Alcance: la aplicación de escritorio (`crates/core`, `crates/app`, `ui/`) y
la herramienta de firma (`crates/catalog-tools`). No cubre la infraestructura
de los editores ni los servidores de descarga de terceros.

## Activos a proteger

1. **Integridad del catálogo:** que solo aparezcan juegos autorizados y que
   una revocación surta efecto.
2. **Integridad de los archivos descargados:** que lo instalado sea
   exactamente lo que publicó la fuente.
3. **Clave privada de firma:** custodiada por el administrador. Si se filtra,
   se pueden publicar índices falsos.
4. **Equipo del usuario:** que una descarga o un archivo malicioso no escriba
   fuera de su carpeta ni ejecute nada por sí mismo.
5. **Privacidad del usuario:** en BitTorrent, la IP es visible para trackers y
   pares.

## Actores y límites de confianza

| Actor | Confianza |
|---|---|
| Administrador (firma índices, aprueba fuentes) | Confiable. Custodia la clave privada. |
| Fuente autorizada (sirve archivos y `.torrent`) | Parcialmente confiable: puede servir contenido alterado o cambiar sus servidores. |
| Red entre el equipo y la fuente | No confiable. |
| Trackers y pares BitTorrent | No confiables. |
| Contenido del archivo descargado (zip) | No confiable. |
| Índice firmado | Confiable solo si su firma Ed25519 coincide con una clave embebida. |
| Usuario local | Confiable para sus propias decisiones (desinstalar, reintentar). |

## Amenazas y mitigaciones

### T1. Índice falsificado o alterado

**Amenaza:** alguien modifica el índice para añadir juegos o cambiar hashes.

- **Implementada:** el índice va firmado con Ed25519 y la app verifica la firma
  con claves públicas embebidas. Los campos desconocidos se rechazan
  (`deny_unknown_fields`). Un payload alterado no cambia el catálogo (prueba
  `un_payload_alterado_se_rechaza_y_el_catalogo_no_cambia`).
- **Riesgo residual:** si la clave privada se filtra, la firma ya no protege.
  Ver T4.

### T2. Rollback a un índice antiguo

**Amenaza:** reinstalar un índice anterior para reactivar un juego revocado.

- **Implementada:** anti-rollback por número de secuencia. Un índice con
  secuencia menor se rechaza, y uno con la misma secuencia y contenido
  distinto también. Prueba: `un_indice_antiguo_no_puede_reactivar_una_revocacion`.
- **Pendiente:** comprobar que la última secuencia aplicada sobrevive a un
  reinicio. Revisar al implementar la descarga del índice desde servidor.

### T3. Descarga desde un origen no autorizado

**Amenaza:** la app descarga de un servidor que el administrador no aprobó,
por ejemplo mediante una redirección.

- **Implementada:** cada URL debe ser `https` y su host debe estar en
  `allowed_domains`. Cada redirección se valida de nuevo. Pruebas:
  `una_url_fuera_de_la_politica_no_llega_a_pedirse` y
  `una_redireccion_a_un_dominio_no_autorizado_se_rechaza`.
- **Implementada:** un juego sin autorización activa no se puede encolar ni
  descargar (`no_se_encola_un_juego_retirado`).

### T4. Clave de firma comprometida

**Amenaza:** la clave privada se filtra y alguien firma índices válidos.

- **Implementada parcialmente:** la clave privada no está en el repositorio,
  ni en CI, ni en la aplicación. La herramienta `catalog-tools` no se
  distribuye con el launcher.
- **Pendiente:** procedimiento de rotación de claves y revocación de una
  clave comprometida. La lista de claves de confianza en `release` está vacía
  hasta que exista la clave de producción.

### T5. Archivo alterado durante la descarga o en el servidor

**Amenaza:** el archivo servido no coincide con lo que publicó el administrador.

- **Implementada:** cada archivo se verifica con su SHA-256 publicado antes de
  considerarlo completo. Si no coincide, el parcial se borra para que el
  siguiente intento empiece de cero. Pruebas en `verificacion.rs` y
  `gestor.rs`.
- **Pendiente:** la verificación se conecta a la descarga HTTP, pero aún no
  hay una prueba de extremo a extremo con un servidor real.

### T6. Zip malicioso: rutas que escapan de la carpeta (zip slip)

**Amenaza:** una entrada como `../../.bashrc` escribe fuera del juego.

- **Implementada:** cada ruta de la entrada se valida antes de escribir.
  Se rechazan `..`, rutas absolutas, letras de unidad y bytes nulos. Los
  separadores `\` se normalizan. Pruebas en `instalacion.rs`.
- **Pendiente:** no hay prueba de un zip malicioso real que intente escribir
  fuera de la carpeta; solo se prueba la validación de rutas.

### T7. Zip malicioso: enlaces simbólicos

**Amenaza:** un enlace simbólico apunta fuera de la carpeta y una escritura
posterior llega a otro sitio.

- **Implementada:** un zip que contenga una entrada con tipo enlace simbólico
  se rechaza entero. Prueba: `un_enlace_simbolico_se_detecta_por_sus_permisos`.

### T8. Instalación interrumpida o corrupta

**Amenaza:** un juego a medias se toma por instalado.

- **Implementada:** la extracción va a una carpeta temporal y solo se renombra
  a su nombre final cuando termina. Si falla, la temporal se borra. Un zip que
  no es válido no deja restos (`un_archivo_que_no_es_zip_no_deja_nada_instalado`).
- **Implementada:** un zip válido se extrae en `carpeta/slug` y la descarga
  queda instalada. Pruebas en `gestor.rs` (`pruebas_instalacion`), que cubren
  también la carpeta ya existente y la ausencia de carpeta configurada.
- **Implementada:** cancelar durante la extracción la interrumpe y deshace la
  instalación: la carpeta temporal y, si ya estaba colocada, la carpeta del juego
  se borran. La cancelación se consulta antes de cada entrada del zip, antes de
  colocar la carpeta y después de colocarla (`instalar_interrumpible`, pruebas
  `cancelar_en_cualquier_punto_no_deja_nada_instalado` y
  `cancelar_antes_de_extraer_no_instala_y_termina_interrumpida`).

### T9. Borrado accidental o maligno de archivos del usuario

**Amenaza:** la app borra archivos fuera de la carpeta de juegos, o borra una
copia instalada por una revocación.

- **Implementada:** la desinstalación solo borra `carpeta/slug`, con validación
  del identificador (`desinstalar_borra_solo_la_carpeta_del_juego`). Una
  revocación nunca borra copias instaladas (decisión de producto, ver
  `docs/authorizations.md`).
- **Implementada:** los identificadores con separadores o `..` se rechazan
  antes de tocar el disco (`un_identificador_con_separadores_no_llega_al_disco`).
- **Implementada:** la carpeta de instalación debe ser una ruta absoluta. Si
  falta, se crea; si no admite escritura, no se guarda y se muestra el motivo
  (`una_ruta_vacia_o_relativa_se_rechaza_sin_tocar_el_disco`,
  `crea_la_carpeta_si_falta_y_no_deja_restos`). Por defecto se usa
  `%LOCALAPPDATA%\going-merry\games`.
- **Pendiente:** la biblioteca todavía no lista los juegos instalados, así que
  el usuario no los ve desde la aplicación.

### T10. BitTorrent: subida no deseada y trackers ajenos

**Amenaza:** la app sirve contenido a otros pares, o contacta trackers que la
fuente no declaró.

- **Política:** la subida está desactivada en el MVP, y solo se usan los
  trackers del `.torrent` firmado. Los magnet links que añadan trackers se
  rechazan.
- **Pendiente:** no están integrados en la app. El spike con librqbit debe
  confirmar estas restricciones (trackers, subida y reanudación) antes de
  integrarse.

### T11. Exposición de la IP en BitTorrent

**Amenaza:** el usuario no sabe que trackers y pares ven su IP.

- **Pendiente:** la interfaz debe advertirlo antes de iniciar una descarga
  BitTorrent. Requisito en `docs/authorizations.md`, sección 3.

### T12. Revocación que no llega al usuario

**Amenaza:** una fuente se revoca, pero la app sigue descargando de ella.

- **Implementada en el núcleo:** la revocación bloquea descargas nuevas,
  detiene la cola y conserva los bytes parciales (pruebas
  `una_fuente_revocada_detiene_la_cola_y_conserva_los_bytes` y
  `reanudar_una_descarga_de_fuente_revocada_se_rechaza`).
- **Implementada:** `catalogo_aplicar` revisa las descargas no terminadas al
  aplicar un índice nuevo: las pausa con motivo y conserva sus datos
  (`Gestor::revisar_autorizaciones`, pruebas en `gestor.rs`,
  `pruebas_revocacion`).
- **Pendiente:** nada obtiene índices nuevos todavía. La comprobación periódica
  del catálogo no existe, así que la revocación solo llega si alguien llama al
  comando.

### T13. Datos simulados que parecen reales

**Amenaza:** el usuario cree que una acción funciona cuando no hace nada, o
toma datos de prueba por reales.

- **Implementada:** los datos simulados solo se usan fuera de Tauri. El índice
  de prueba solo se carga en `debug`, y en `release` la lista de claves de
  confianza está vacía, así que no hay catálogo.
- **Pendiente:** varios servicios de la interfaz (biblioteca, notificaciones y
  ajustes) siguen usando datos simulados dentro de Tauri.

### T14. Superficie de comandos IPC

**Amenaza:** la interfaz llama a comandos que no debería poder usar.

- **Pendiente:** no hay una revisión formal de los comandos Tauri expuestos ni
  de sus permisos. Revisar antes del empaquetado.

## Fuera de alcance por ahora

- Actualizaciones automáticas del propio launcher.
- Cifrado de la base de datos local. Los datos guardados (cola, historial) no
  son sensibles en el MVP.
- Protección frente a un malware que ya tenga acceso al equipo del usuario.

## Cómo mantener este documento

- Cuando una amenaza pase de pendiente a implementada, enlaza la prueba que la
  cubre.
- Si aparece una amenaza nueva, añádela con su estado real, no con el estado
  que se espera.
