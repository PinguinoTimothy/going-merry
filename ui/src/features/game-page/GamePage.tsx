import { useState } from "react";
import { Link, useParams, useNavigate } from "react-router";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { LicenciaBadge } from "../../components/LicenciaBadge";
import { ETIQUETA_PLATAFORMA, formatBytes, formatFecha, formatFechaHora } from "../../components/formato";
import { useCargar } from "../../hooks/useCargar";
import { obtenerJuego } from "../../services/catalog";
import { desinstalar, listarHistorial, listarInstalados } from "../../services/library";
import { espacioLibre } from "../../services/settings";
import { useDescargas } from "../../store/downloads";
import { accionPrincipal, FACTOR_ESPACIO } from "./accion";

export function GamePage() {
  const { slug = "" } = useParams();
  const navegar = useNavigate();
  const juego = useCargar(() => obtenerJuego(slug), [slug]);
  const instalados = useCargar(listarInstalados, [slug]);
  const historial = useCargar(() => listarHistorial(slug), [slug]);
  const espacio = useCargar(espacioLibre, [slug]);
  const descargas = useDescargas((s) => s.items);
  const encolarDescarga = useDescargas((s) => s.encolar);
  const [mensaje, setMensaje] = useState<string | undefined>(undefined);

  if (juego.cargando) return <p role="status">Cargando ficha…</p>;
  if (juego.error) {
    return <EstadoMensaje tipo="error" titulo="No se pudo cargar la ficha" descripcion={juego.error} />;
  }
  if (!juego.datos) {
    return (
      <EstadoMensaje
        titulo="Juego no encontrado"
        descripcion="Este juego no existe en el catálogo."
        accion={<Link to="/catalogo">Volver al catálogo</Link>}
      />
    );
  }

  const g = juego.datos;
  const instalado = instalados.datos?.find((i) => i.slug === slug);
  const descargaActiva = descargas.some(
    (d) => d.slug === slug && ["queued", "running", "paused", "verifying", "extracting"].includes(d.state),
  );
  // La descarga más reciente que no está cancelada decide si el juego ya está ocupado.
  const estadoDescarga = descargas.filter((d) => d.slug === slug && d.state !== "cancelled").at(-1)?.state;
  const libre = espacio.datos ?? 0;
  const accion = accionPrincipal({
    juego: g,
    instalado,
    descargaActiva,
    estadoDescarga,
    espacioLibreBytes: libre,
  });

  async function encolar() {
    setMensaje(undefined);
    await encolarDescarga({
      slug: g.slug,
      title: g.title,
      sizeBytes: g.sizeBytes,
    });
    // El store guarda el motivo si el núcleo rechaza la orden (por ejemplo, una fuente revocada).
    setMensaje(useDescargas.getState().ultimoError ?? "Añadido a la cola de descargas.");
  }

  async function quitar() {
    await desinstalar(g.slug);
    navegar("/biblioteca");
  }

  const motivoId = "motivo-accion";

  return (
    <div className="pagina ficha">
      {g.catalogStatus === "withdrawn" && (
        <div className="banda-aviso" role="alert">
          Este juego fue retirado del catálogo. {g.unauthorizedReason}
        </div>
      )}

      <header className="ficha-cabecera">
        <div className="ficha-portada" style={{ background: g.coverColor }} aria-hidden="true" />
        <div>
          <h1>{g.title}</h1>
          <p className="texto-secundario">{g.publisher}</p>
          <dl className="datos-compactos">
            <dt>Versión</dt>
            <dd>{g.version}</dd>
            <dt>Tamaño</dt>
            <dd>{formatBytes(g.sizeBytes)}</dd>
            <dt>Plataformas</dt>
            <dd>{g.platforms.map((p) => ETIQUETA_PLATAFORMA[p]).join(", ")}</dd>
            <dt>Licencia</dt>
            <dd><LicenciaBadge licencia={g.license} /></dd>
          </dl>

          <div className="fila-acciones">
            {accion.tipo === "instalar" && (
              <button type="button" onClick={encolar} disabled={!accion.habilitado} aria-describedby={accion.motivo ? motivoId : undefined}>
                Instalar
              </button>
            )}
            {accion.tipo === "actualizar" && (
              <button type="button" onClick={encolar} disabled={!accion.habilitado}>
                Actualizar a {instalado?.latestVersion}
              </button>
            )}
            {accion.tipo === "jugar" && (
              <button type="button" disabled aria-describedby={accion.motivo ? motivoId : undefined}>
                Jugar
              </button>
            )}
            {accion.tipo === "en_curso" && (
              <Link to="/descargas" className="boton">Ver descarga en curso</Link>
            )}
            {accion.tipo === "no_disponible" && (
              <button type="button" disabled aria-describedby={motivoId}>No disponible</button>
            )}
            {instalado && (
              <button type="button" className="boton-secundario" onClick={quitar}>
                Desinstalar
              </button>
            )}
          </div>

          {accion.motivo && (
            <p id={motivoId} className="motivo">{accion.motivo}</p>
          )}
          {mensaje && <p role="status">{mensaje}</p>}

          {accion.tipo === "instalar" && (
            <fieldset className="panel-instalacion">
              <legend>Instalación</legend>
              <p className="texto-secundario">
                Todavía no se puede elegir la carpeta de instalación desde la aplicación.
              </p>
              <p className="texto-secundario">
                Espacio libre: {formatBytes(libre)}. Espacio requerido estimado:{" "}
                {formatBytes(g.sizeBytes * FACTOR_ESPACIO)} (descarga y extracción).
              </p>
            </fieldset>
          )}
        </div>
      </header>

      <section aria-labelledby="titulo-capturas">
        <h2 id="titulo-capturas">Capturas</h2>
        <div className="galeria">
          {g.screenshotColors.map((color, i) => (
            <div
              key={i}
              className="captura"
              style={{ background: color }}
              role="img"
              aria-label={`Captura ${i + 1} de ${g.title}`}
            />
          ))}
        </div>
      </section>

      <section aria-labelledby="titulo-descripcion">
        <h2 id="titulo-descripcion">Descripción</h2>
        <p>{g.description}</p>
        <p className="texto-secundario">
          {g.genres.join(", ")} · {g.tags.join(", ")} · Publicado el {formatFecha(g.releaseDate)}
        </p>
      </section>

      <section aria-labelledby="titulo-requisitos">
        <h2 id="titulo-requisitos">Requisitos</h2>
        <dl className="datos-compactos">
          <dt>Mínimos</dt>
          <dd>{g.requirements.minimum}</dd>
          <dt>Recomendados</dt>
          <dd>{g.requirements.recommended}</dd>
        </dl>
      </section>

      <section aria-labelledby="titulo-origen" className="bloque-origen">
        <h2 id="titulo-origen">Origen y licencia</h2>
        <dl className="datos-compactos">
          <dt>Fuente</dt>
          <dd>{g.origin.sourceName}</dd>
          <dt>Editor</dt>
          <dd>{g.origin.publisher}</dd>
          <dt>Tipo de licencia</dt>
          <dd><LicenciaBadge licencia={g.license} /></dd>
          <dt>Referencia del acuerdo</dt>
          <dd>{g.origin.agreementRef}</dd>
        </dl>
      </section>

      <section aria-labelledby="titulo-historial">
        <h2 id="titulo-historial">Historial</h2>
        {historial.datos && historial.datos.length === 0 && (
          <EstadoMensaje titulo="Sin eventos registrados" />
        )}
        <ul className="lista-simple">
          {historial.datos?.map((e, i) => (
            <li key={i}>
              {formatFechaHora(e.occurredAt)} · {e.action} {e.version} ·{" "}
              <span className={e.result === "ok" ? "" : "texto-error"}>
                {e.result === "ok" ? "correcto" : "fallido"}
              </span>
              {e.detail && <span className="texto-secundario"> — {e.detail}</span>}
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
