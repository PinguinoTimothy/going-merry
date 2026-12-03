# Procedimiento de autorización de fuentes y juegos

Este documento describe cómo se da de alta, se mantiene y se revoca una
autorización de distribución. Describe el comportamiento del producto y del
proceso; el código lo implementa en `crates/core` y `crates/catalog-tools`.

## 1. Quién decide

- **Alta de una fuente y de una autorización:** lo aprueba el administrador
  de la app, después de revisar la evidencia. No existe un panel de
  administración dentro del launcher.
- **Firma del índice:** la hace el administrador con `catalog-tools`, fuera
  de la app y, en lo posible, en un equipo que no sea el de uso diario.
- **Clave de firma:** solo el administrador la custodia. Nunca se guarda en
  el repositorio, en CI ni en la aplicación.

## 2. Qué se necesita para dar de alta una fuente

Una fuente es una entidad que distribuye archivos de uno o varios juegos
con permiso del titular. Para darla de alta:

1. **Identidad del titular:** editor o autor, con un contacto verificable.
2. **Acuerdo o licencia:** referencia del documento (`agreement_ref`) y
   una URL de evidencia por autorización (`evidence_url`), con su SHA-256
   (`evidence_hash`).
3. **Dominios de distribución:** lista explícita (`allowed_domains`). El
   launcher no descargará de ningún host que no esté en esa lista, ni
   siquiera tras una redirección.
4. **Protocolos permitidos:** `http`, `torrent` o ambos. Solo se usa el
   protocolo que la fuente declara.

## 3. Qué se necesita para autorizar un juego

Cada autorización relaciona un juego con una fuente:

- `game_slug` y `source_id`.
- `status`: `active` o `revoked`.
- `evidence_url` (HTTPS) y `evidence_hash` (SHA-256 del documento).
- `granted_at`.

Cada archivo descargable debe tener una autorización activa o revocada
para su fuente. Un archivo sin autorización no pasa la validación del índice.

### Archivos BitTorrent

Cuando la fuente publica un `.torrent`:

- El índice incluye el SHA-256 del fichero `.torrent` (`file_sha256`), el
  infohash y la lista de trackers. El launcher verifica el `.torrent` contra
  ese hash antes de usarlo.
- Solo se usan los trackers declarados en el índice firmado. Los magnet
  links que añadan trackers se rechazan.
- DHT y PEX están permitidos, según la decisión del administrador.
- **La subida está desactivada.** El launcher descarga, pero no sirve piezas
  a otros pares. Esto evita que la app redistribuya contenido.
- La interfaz advierte de que la IP es visible para trackers y pares.

## 4. Verificación de integridad

- El índice se firma con Ed25519. La app solo confía en las claves públicas
  embebidas. El sobre indica qué clave se usó, pero no puede añadir claves.
- Cada archivo descargado se verifica con su SHA-256 publicado en el índice.
  Si no coincide, se descarta y se registra un error.
- Un índice con secuencia menor que la aplicada se rechaza (anti-rollback).
  Un índice con la misma secuencia y contenido distinto también se rechaza.

## 5. Revocación

La revocación se publica como un índice nuevo con más secuencia. Al aplicarse:

| Elemento | Comportamiento |
|---|---|
| Fuente revocada | Se bloquean todas sus descargas nuevas y actualizaciones. |
| Autorización revocada | El juego deja de estar listado si no le queda ninguna autorización activa. |
| Descargas en curso de esa fuente | Se detienen. Los datos parciales se conservan hasta que el usuario decida. No se borran automáticamente. |
| Copia instalada | Se conserva. El juego aparece en la biblioteca con un aviso de retirada. |
| Actualizaciones de un juego revocado | Bloqueadas. |

**Ninguna revocación borra archivos instalados en el equipo del usuario.**
La decisión de desinstalar corresponde siempre al usuario. Esto debe quedar
reflejado en los términos de uso.

Decisión sobre transferencias ya terminadas: si una descarga ha recibido todos
sus bytes antes de que llegue la revocación, se verifica con su SHA-256 y se
instala. La autorización se comprobó al empezar y el archivo es el publicado. La
revocación detiene lo que aún no ha llegado; no borra ni descarta lo ya recibido.

La revocación se aplica en la misma transacción en memoria que el índice
nuevo. No hay estados intermedios, y no hace falta reiniciar la aplicación.
El launcher comprueba el índice al arrancar y de forma periódica. Mientras
el equipo no esté conectado, la última revocación aplicada sigue vigente.

## 6. Checklist de alta

- [ ] Identidad del titular verificada.
- [ ] Acuerdo o licencia revisado y referencia asignada.
- [ ] Evidencia en HTTPS, con SHA-256 registrado.
- [ ] Dominios de distribución declarados y accesibles solo por HTTPS.
- [ ] Trackers declarados, si hay torrent.
- [ ] Índice validado con `catalog-tools validar`.
- [ ] Índice firmado con `catalog-tools firmar`.
- [ ] Sobre firmado publicado y comprobado con la clave pública embebida.

## 7. Checklist de revocación

- [ ] Motivo registrado en `revoked_reason`.
- [ ] Índice nuevo con más secuencia que el publicado.
- [ ] Fuente o autorización marcada como `revoked`.
- [ ] Índice validado y firmado.
- [ ] Publicado en el servidor del catálogo.
- [ ] Comprobado en un cliente que la retirada se aplica sin reiniciar.

## 8. Decisiones de producto pendientes

Estas decisiones no están tomadas. Mientras no se resuelvan, la interfaz no
ofrece la opción correspondiente y lo indica en pantalla.

- **Cancelar durante la instalación.** Decidido: cancelar deshace la instalación.
  Mientras se extrae, la cancelación para la extracción y borra lo escrito. Tras
  colocar la carpeta del juego, si se cancela, la carpeta también se borra. El
  archivo descargado se borra y la descarga queda cancelada. Nunca queda un juego
  instalado con la descarga cancelada. Motivo: la cola y el disco deben coincidir,
  y la alternativa (esperar a la extracción) obligaba a mantener un juego que el
  usuario ya no quiere.

- **BitTorrent: decisiones técnicas del spike.** Decidido:
  - Sin subida: `disable_upload` y la feature `disable-upload` de librqbit.
  - Sin trackers globales. Solo se aceptan `.torrent` cuyo SHA-256 e infohash
    coinciden con los publicados y cuyos trackers están declarados en el índice.
  - Sin magnet links. Su lista de trackers no se puede comprobar antes de usarla,
    así que se rechazan todos, no solo los que añaden trackers.
  - Sin descubrimiento local (LSD). No estaba en las decisiones de producto y
    no se activa sin decisión explícita.
  - DHT y PEX permitidos, como ya se decidió.
  - Requisito técnico: librqbit 9.1.0 abre siempre un socket UDP en `[::]:0` para
    los trackers, así que el sistema debe soportar sockets IPv6, aunque la red sea
    solo IPv4. Revisar si una versión futura lo evita.
  - Reanudación tras reinicio (decisión del usuario, opción C). La persistencia
    de librqbit (`persistence`) no se usa: al crear la sesión restaura todos los
    torrents guardados antes de que `Gestor` pueda revisarlos. En su lugar, la app
    guarda el `.torrent` verificado y su carpeta de salida en su propia base de
    datos. Al arrancar, `Gestor` revisa las autorizaciones y solo añade a librqbit,
    en pausa, los torrents que siguen autorizados. Los revocados se pausan con motivo
    y conservan sus datos. Sin `fastresume`: librqbit revalida las piezas existentes.
    Carpeta de persistencia: `<app_data_dir>/bittorrent/`, junto a `descargas.sqlite`.
  - Origen del `.torrent` (decisión del usuario, opción A). El índice incluye una
    URL para el `.torrent`, además del SHA-256, el infohash y los trackers. La app
    lo descarga por HTTP con las mismas reglas que un archivo del juego y lo
    verifica contra su SHA-256 antes de usarlo. Esto cambia el formato del índice.
    Pendiente: cómo convive el formato nuevo con las apps que ya están instaladas
    (versión de formato y calendario de publicación). Hasta que se decida, el índice
    nuevo no se publica.
  - Prueba de extremo a extremo (decisión del usuario, opción a). Un peer simulado
    descarga sin subida en la sesión de la prueba. No se añade ninguna opción de
    subida al código de producción.

- **Carpeta de instalación.** Decidido:
  - El usuario puede elegir la carpeta en los ajustes de la aplicación.
  - Carpeta por defecto: `%LOCALAPPDATA%\going-merry\games`.
  - Antes de aceptar una carpeta, la aplicación la crea si falta y comprueba
    que se puede escribir en ella. Si no se puede, no la guarda y muestra el
    motivo.

  Estado: el núcleo y los comandos de ajustes aplican estas reglas, y la
  pantalla de ajustes permite cambiar la carpeta dentro de la aplicación de
  escritorio. Al verificarse una descarga, el juego se extrae en esta carpeta y
  el archivo descargado se borra. Si la extracción falla, la descarga queda
  fallida y se conserva el archivo. La ficha del juego no muestra ningún campo
  editable.
