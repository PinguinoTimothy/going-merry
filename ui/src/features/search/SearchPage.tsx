import { useSearchParams } from "react-router";
import { TarjetaJuego } from "../../components/TarjetaJuego";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { ETIQUETA_PLATAFORMA } from "../../components/formato";
import { filtrarJuegos, valoresDeFiltro, type Filtros } from "../../domain/search";
import type { LicenseCode, Platform } from "../../domain/types";
import { listarJuegos } from "../../services/catalog";
import { useCargar } from "../../hooks/useCargar";

const LICENCIAS: { valor: LicenseCode; etiqueta: string }[] = [
  { valor: "freeware", etiqueta: "Freeware" },
  { valor: "open_source", etiqueta: "Código abierto" },
  { valor: "own_title", etiqueta: "Título propio" },
  { valor: "publisher_agreement", etiqueta: "Acuerdo con editor" },
];

const PLATAFORMAS: Platform[] = ["windows", "linux", "macos"];

/**
 * Buscador. Todo el estado de búsqueda vive en la URL, de forma que un
 * enlace reproduce exactamente la misma consulta.
 */
export function SearchPage() {
  const [params, setParams] = useSearchParams();
  const juegos = useCargar(listarJuegos);

  const filtros: Filtros = {
    texto: params.get("q") ?? "",
    ...(params.get("genero") ? { genero: params.get("genero")! } : {}),
    ...(params.get("plataforma") ? { plataforma: params.get("plataforma") as Platform } : {}),
    ...(params.get("etiqueta") ? { etiqueta: params.get("etiqueta")! } : {}),
    ...(params.get("licencia") ? { licencia: params.get("licencia") as LicenseCode } : {}),
  };

  function actualizar(clave: string, valor: string) {
    const siguiente = new URLSearchParams(params);
    if (valor) siguiente.set(clave, valor);
    else siguiente.delete(clave);
    setParams(siguiente, { replace: true });
  }

  const todos = juegos.datos ?? [];
  const valores = valoresDeFiltro(todos);
  const resultados = filtrarJuegos(todos, filtros);

  return (
    <div className="pagina">
      <h1>Buscar</h1>

      <div className="fila-filtros">
        <label>
          Nombre
          <input
            type="search"
            value={filtros.texto}
            onChange={(e) => actualizar("q", e.target.value)}
            placeholder="Nombre del juego"
          />
        </label>
        <label>
          Género
          <select value={filtros.genero ?? ""} onChange={(e) => actualizar("genero", e.target.value)}>
            <option value="">Todos</option>
            {valores.generos.map((g) => (
              <option key={g} value={g}>{g}</option>
            ))}
          </select>
        </label>
        <label>
          Plataforma
          <select
            value={filtros.plataforma ?? ""}
            onChange={(e) => actualizar("plataforma", e.target.value)}
          >
            <option value="">Todas</option>
            {PLATAFORMAS.filter((p) => valores.plataformas.includes(p)).map((p) => (
              <option key={p} value={p}>{ETIQUETA_PLATAFORMA[p]}</option>
            ))}
          </select>
        </label>
        <label>
          Etiqueta
          <select value={filtros.etiqueta ?? ""} onChange={(e) => actualizar("etiqueta", e.target.value)}>
            <option value="">Todas</option>
            {valores.etiquetas.map((t) => (
              <option key={t} value={t}>{t}</option>
            ))}
          </select>
        </label>
        <label>
          Licencia
          <select value={filtros.licencia ?? ""} onChange={(e) => actualizar("licencia", e.target.value)}>
            <option value="">Todas</option>
            {LICENCIAS.map((l) => (
              <option key={l.valor} value={l.valor}>{l.etiqueta}</option>
            ))}
          </select>
        </label>
      </div>

      {juegos.cargando && <p role="status">Cargando catálogo…</p>}
      {juegos.error && (
        <EstadoMensaje tipo="error" titulo="No se pudo buscar" descripcion={juegos.error} accion={<button onClick={juegos.recargar}>Reintentar</button>} />
      )}
      {juegos.datos && resultados.length === 0 && (
        <EstadoMensaje titulo="Sin resultados" descripcion="Prueba con otro nombre o quita algún filtro." />
      )}
      <p className="texto-secundario" aria-live="polite">
        {juegos.datos ? `${resultados.length} resultado(s)` : ""}
      </p>
      <div className="cuadricula">
        {resultados.map((j) => (
          <TarjetaJuego key={j.slug} juego={j} />
        ))}
      </div>
    </div>
  );
}
