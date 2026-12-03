import { Link } from "react-router";
import type { DownloadItem } from "../../domain/types";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { ProgresoBarra } from "../../components/ProgresoBarra";
import { formatBytes } from "../../components/formato";
import { useDescargas, descargasActivas } from "../../store/downloads";
import { useAjustes } from "../../store/settings";

const ETIQUETA_ESTADO: Record<DownloadItem["state"], string> = {
  queued: "En cola",
  running: "Descargando",
  paused: "Pausada",
  downloaded: "Descargada",
  installed: "Instalada",
  verifying: "Verificando",
  extracting: "Extrayendo",
  completed: "Completada",
  failed: "Fallida",
  cancelled: "Cancelada",
};

function tiempoRestante(d: DownloadItem): string {
  if (d.bytesPerSecond <= 0) return "—";
  const segundos = Math.round((d.bytesTotal - d.bytesDone) / d.bytesPerSecond);
  if (segundos < 60) return `${segundos} s`;
  return `${Math.round(segundos / 60)} min`;
}

function FilaDescarga({ d }: { d: DownloadItem }) {
  const pausar = useDescargas((s) => s.pausar);
  const reanudar = useDescargas((s) => s.reanudar);
  const cancelar = useDescargas((s) => s.cancelar);
  const reintentar = useDescargas((s) => s.reintentar);

  return (
    <li className="fila-descarga">
      <div className="fila-descarga-cabecera">
        <strong>{d.title}</strong>
        <span className={`estado-descarga estado-${d.state}`}>{ETIQUETA_ESTADO[d.state]}</span>
      </div>
      <ProgresoBarra valor={d.bytesDone} total={d.bytesTotal} etiqueta={`Progreso de ${d.title}`} />
      <p className="texto-secundario">
        {formatBytes(d.bytesDone)} de {formatBytes(d.bytesTotal)}
        {d.state === "running" && ` · ${formatBytes(d.bytesPerSecond)}/s · ${tiempoRestante(d)} restantes`}
      </p>
      {d.errorMessage && <p className="texto-error">{d.errorMessage}</p>}
      {d.state === "downloaded" && (
        <p className="texto-secundario">La verificación y la instalación llegan con la fase 6.</p>
      )}
      <div className="fila-acciones">
        {(d.state === "running" || d.state === "queued") && (
          <button type="button" onClick={() => pausar(d.id)}>Pausar</button>
        )}
        {d.state === "paused" && (
          <button type="button" onClick={() => reanudar(d.id)}>Reanudar</button>
        )}
        {(d.state === "running" || d.state === "queued" || d.state === "paused") && (
          <button type="button" className="boton-secundario" onClick={() => cancelar(d.id)}>Cancelar</button>
        )}
        {(d.state === "failed" || d.state === "cancelled") && (
          <button type="button" onClick={() => reintentar(d.id)}>Reintentar</button>
        )}
      </div>
    </li>
  );
}

function Seccion({ titulo, items, vacio }: { titulo: string; items: DownloadItem[]; vacio: string }) {
  return (
    <section aria-label={titulo}>
      <h2>{titulo}</h2>
      {items.length === 0 ? (
        <EstadoMensaje titulo={vacio} />
      ) : (
        <ul className="lista-simple">
          {items.map((d) => (
            <FilaDescarga key={d.id} d={d} />
          ))}
        </ul>
      )}
    </section>
  );
}

export function DownloadsPage() {
  const items = useDescargas((s) => s.items);
  const ultimoError = useDescargas((s) => s.ultimoError);
  const maximo = useAjustes((s) => s.ajustes?.maxConcurrentDownloads) ?? 2;

  const cola = items.filter((d) => ["running", "queued", "paused"].includes(d.state));
  const verificacion = items.filter((d) => ["verifying", "extracting"].includes(d.state));
  const errores = items.filter((d) => d.state === "failed");
  const terminadas = items.filter((d) => ["downloaded", "installed", "completed", "cancelled"].includes(d.state));
  const enCurso = items.filter((d) => d.state === "running").length;

  return (
    <div className="pagina">
      <h1>Descargas</h1>
      <p className="texto-secundario" aria-live="polite">
        {enCurso} de {maximo} descargas simultáneas activas · {descargasActivas(items)} pendientes en total
      </p>

      {ultimoError && (
        <p role="alert" className="texto-error">
          {ultimoError}
        </p>
      )}

      <Seccion titulo="Cola" items={cola} vacio="No hay descargas en cola" />
      <Seccion titulo="Verificación y extracción" items={verificacion} vacio="Nada se está verificando ni extrayendo" />
      <Seccion titulo="Errores" items={errores} vacio="No hay errores de descarga" />
      {errores.length > 0 && (
        <p>
          Consulta el detalle en <Link to="/configuracion">el registro de errores</Link>.
        </p>
      )}
      <Seccion titulo="Terminadas" items={terminadas} vacio="Aún no hay descargas terminadas" />
    </div>
  );
}
