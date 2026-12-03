import { useEffect, useState, type FormEvent } from "react";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { formatBytes, formatFechaHora } from "../../components/formato";
import type { Theme } from "../../domain/types";
import { ping, type PingResponse } from "../../services/core";
import { listarErrores } from "../../services/notifications";
import { listarInstalados } from "../../services/library";
import {
  cambiarCarpetaInstalacion,
  obtenerCarpetaInstalacion,
  puedeElegirCarpetaInstalacion,
} from "../../services/settings";
import { useCargar } from "../../hooks/useCargar";
import { useAjustes } from "../../store/settings";

const TEMAS: { valor: Theme; etiqueta: string }[] = [
  { valor: "system", etiqueta: "Según el sistema" },
  { valor: "light", etiqueta: "Claro" },
  { valor: "dark", etiqueta: "Oscuro" },
];

/** Comprueba la comunicación con el núcleo. Útil para diagnóstico. */
function EstadoNucleo() {
  const [resultado, setResultado] = useState<PingResponse | string | undefined>(undefined);

  useEffect(() => {
    ping()
      .then(setResultado)
      .catch((err: unknown) => setResultado(err instanceof Error ? err.message : String(err)));
  }, []);

  if (resultado === undefined) return <p role="status">Comprobando…</p>;
  if (typeof resultado === "string") return <p role="alert">Sin respuesta: {resultado}</p>;
  return <p>Núcleo activo (v{resultado.core_version}).</p>;
}

/** Carpeta donde se instalan los juegos. Solo se guarda si el núcleo la acepta. */
function CarpetaDeInstalacion() {
  const carpeta = useCargar(obtenerCarpetaInstalacion);
  const [borrador, setBorrador] = useState("");
  const [error, setError] = useState<string | undefined>(undefined);
  const [guardando, setGuardando] = useState(false);
  const editable = puedeElegirCarpetaInstalacion();
  const rutaActual = carpeta.datos?.ruta;

  useEffect(() => {
    if (rutaActual) setBorrador(rutaActual);
  }, [rutaActual]);

  async function guardar(evento: FormEvent<HTMLFormElement>) {
    evento.preventDefault();
    const ruta = borrador.trim();
    if (!ruta) {
      setError("escribe una ruta completa, por ejemplo C:\\Juegos.");
      return;
    }
    setGuardando(true);
    setError(undefined);
    try {
      await cambiarCarpetaInstalacion(ruta);
      carpeta.recargar();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setGuardando(false);
    }
  }

  if (carpeta.cargando) return <p role="status">Cargando carpeta de instalación…</p>;
  if (carpeta.error) return <p role="alert">No se pudo leer la carpeta de instalación: {carpeta.error}</p>;
  const datos = carpeta.datos;
  if (!datos) return null;

  return (
    <div>
      <p>
        Directorio de instalación{datos.elegida ? "" : " (por defecto)"}:{" "}
        <strong>{datos.ruta ?? "no disponible"}</strong>
      </p>
      {editable ? (
        <form onSubmit={(e) => void guardar(e)}>
          <label>
            Carpeta de instalación
            <input
              type="text"
              value={borrador}
              disabled={guardando}
              onChange={(e) => setBorrador(e.target.value)}
            />
          </label>{" "}
          <button type="submit" disabled={guardando}>
            {guardando ? "Comprobando…" : "Guardar carpeta"}
          </button>
        </form>
      ) : (
        <p className="texto-secundario">Solo se puede cambiar desde la aplicación de escritorio.</p>
      )}
      {error && <p role="alert">No se ha guardado: {error}</p>}
    </div>
  );
}

export function SettingsPage() {
  const ajustes = useAjustes((s) => s.ajustes);
  const actualizar = useAjustes((s) => s.actualizar);
  const errores = useCargar(listarErrores);
  const instalados = useCargar(listarInstalados);
  const [nivel, setNivel] = useState<"todos" | "warning" | "error">("todos");

  if (!ajustes) return <p role="status">Cargando configuración…</p>;

  const usado = (instalados.datos ?? []).reduce((total, i) => total + i.sizeOnDiskBytes, 0);
  const erroresFiltrados = (errores.datos ?? []).filter((e) => nivel === "todos" || e.level === nivel);

  return (
    <div className="pagina">
      <h1>Configuración</h1>

      <section aria-labelledby="ajustes-general">
        <h2 id="ajustes-general">General</h2>
        <label>
          Tema
          <select value={ajustes.theme} onChange={(e) => void actualizar({ theme: e.target.value as Theme })}>
            {TEMAS.map((t) => (
              <option key={t.valor} value={t.valor}>{t.etiqueta}</option>
            ))}
          </select>
        </label>
        <p>
          Idioma: <strong>Español</strong>
          <span className="texto-secundario"> (el inglés llegará con la localización de la interfaz)</span>
        </p>
        <CarpetaDeInstalacion />
      </section>

      <section aria-labelledby="ajustes-descargas">
        <h2 id="ajustes-descargas">Descargas</h2>
        <label>
          Descargas simultáneas
          <input
            type="number"
            min={1}
            max={4}
            value={ajustes.maxConcurrentDownloads}
            onChange={(e) =>
              void actualizar({ maxConcurrentDownloads: Math.min(4, Math.max(1, Number(e.target.value) || 1)) })
            }
          />
        </label>
        <label>
          Límite de velocidad (bytes por segundo, 0 = sin límite)
          <input
            type="number"
            min={0}
            value={ajustes.maxBytesPerSecond}
            onChange={(e) => void actualizar({ maxBytesPerSecond: Math.max(0, Number(e.target.value) || 0) })}
          />
        </label>
        <label>
          Reintentos ante error de red
          <input
            type="number"
            min={0}
            max={10}
            value={ajustes.maxRetries}
            onChange={(e) => void actualizar({ maxRetries: Math.min(10, Math.max(0, Number(e.target.value) || 0)) })}
          />
        </label>
      </section>

      <section aria-labelledby="ajustes-catalogo">
        <h2 id="ajustes-catalogo">Catálogo</h2>
        <dl className="datos-compactos">
          <dt>Último índice aplicado</dt>
          <dd>Secuencia {ajustes.indexSequence}, firmado el {formatFechaHora(ajustes.indexSignedAt)}</dd>
          <dt>Clave pública</dt>
          <dd>{ajustes.publicKeyId}</dd>
        </dl>
        <label>
          Comprobar el índice cada (horas)
          <input
            type="number"
            min={1}
            value={ajustes.indexCheckIntervalHours}
            onChange={(e) => void actualizar({ indexCheckIntervalHours: Math.max(1, Number(e.target.value) || 1) })}
          />
        </label>
      </section>

      <section aria-labelledby="ajustes-almacenamiento">
        <h2 id="ajustes-almacenamiento">Almacenamiento</h2>
        <p>Espacio ocupado por juegos instalados: {formatBytes(usado)}.</p>
      </section>

      <section aria-labelledby="ajustes-privacidad">
        <h2 id="ajustes-privacidad">Privacidad</h2>
        <p>
          El launcher no envía datos personales. Solo hace peticiones al índice firmado del catálogo
          y a las fuentes autorizadas para descargar juegos.
        </p>
      </section>

      <section aria-labelledby="ajustes-nucleo">
        <h2 id="ajustes-nucleo">Diagnóstico</h2>
        <EstadoNucleo />
      </section>

      <section aria-labelledby="ajustes-registro" id="registro">
        <h2 id="ajustes-registro">Registro de errores</h2>
        <label>
          Nivel
          <select value={nivel} onChange={(e) => setNivel(e.target.value as typeof nivel)}>
            <option value="todos">Todos</option>
            <option value="warning">Avisos</option>
            <option value="error">Errores</option>
          </select>
        </label>
        {errores.error && <EstadoMensaje tipo="error" titulo="No se pudo leer el registro" descripcion={errores.error} />}
        {errores.datos && erroresFiltrados.length === 0 && (
          <EstadoMensaje titulo="No hay entradas en el registro" />
        )}
        <ul className="lista-simple registro">
          {erroresFiltrados.map((e) => (
            <li key={e.id}>
              <span className={`insignia nivel-${e.level}`}>{e.level}</span>{" "}
              <span className="texto-secundario">
                {formatFechaHora(e.occurredAt)} · {e.module} · {e.code}
              </span>
              <div>{e.message}</div>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
