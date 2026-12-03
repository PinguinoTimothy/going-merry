import { useMemo, useState } from "react";
import { Link } from "react-router";
import type { Game, InstalledGame } from "../../domain/types";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { formatBytes } from "../../components/formato";
import { useCargar } from "../../hooks/useCargar";
import { listarJuegos } from "../../services/catalog";
import { desinstalar, listarInstalados, marcarFavorito, marcarOculto } from "../../services/library";
import { MOTIVO_JUGAR_PENDIENTE } from "../game-page/accion";

type Filtro = "todos" | "instalados" | "no_instalados" | "favoritos" | "actualizaciones";

const FILTROS: { valor: Filtro; etiqueta: string }[] = [
  { valor: "todos", etiqueta: "Todos" },
  { valor: "instalados", etiqueta: "Instalados" },
  { valor: "no_instalados", etiqueta: "No instalados" },
  { valor: "favoritos", etiqueta: "Favoritos" },
  { valor: "actualizaciones", etiqueta: "Con actualización" },
];

interface Entrada {
  juego: Game;
  instalado: InstalledGame | undefined;
}

function cumpleFiltro(e: Entrada, filtro: Filtro): boolean {
  switch (filtro) {
    case "todos":
      return true;
    case "instalados":
      return e.instalado !== undefined;
    case "no_instalados":
      return e.instalado === undefined;
    case "favoritos":
      return e.instalado?.favorite === true;
    case "actualizaciones":
      return !!e.instalado && e.instalado.installedVersion !== e.instalado.latestVersion;
  }
}

/**
 * Biblioteca: une el catálogo con las instalaciones locales. Un juego
 * retirado que sigue instalado aparece aquí, con su aviso y opciones claras.
 */
export function LibraryPage() {
  const juegos = useCargar(listarJuegos);
  const instalados = useCargar(listarInstalados);
  const [filtro, setFiltro] = useState<Filtro>("instalados");
  const [avisosCerrados, setAvisosCerrados] = useState<Set<string>>(new Set());

  const entradas = useMemo<Entrada[]>(() => {
    const instalMap = new Map((instalados.datos ?? []).map((i) => [i.slug, i]));
    return (juegos.datos ?? [])
      .filter((j) => j.catalogStatus === "listed" || instalMap.has(j.slug))
      .map((juego) => ({ juego, instalado: instalMap.get(juego.slug) }));
  }, [juegos.datos, instalados.datos]);

  const visibles = entradas.filter((e) => cumpleFiltro(e, filtro));

  async function alternarFavorito(e: Entrada) {
    if (!e.instalado) return;
    await marcarFavorito(e.juego.slug, !e.instalado.favorite);
    instalados.recargar();
  }

  async function alternarOculto(e: Entrada) {
    if (!e.instalado) return;
    await marcarOculto(e.juego.slug, !e.instalado.hidden);
    instalados.recargar();
  }

  async function quitar(e: Entrada) {
    await desinstalar(e.juego.slug);
    instalados.recargar();
  }

  const cargando = juegos.cargando || instalados.cargando;
  const error = juegos.error ?? instalados.error;

  return (
    <div className="pagina">
      <h1>Biblioteca</h1>

      <div role="tablist" aria-label="Filtros de biblioteca" className="pestanas">
        {FILTROS.map((f) => (
          <button
            key={f.valor}
            role="tab"
            type="button"
            aria-selected={filtro === f.valor}
            onClick={() => setFiltro(f.valor)}
          >
            {f.etiqueta}
          </button>
        ))}
      </div>

      {cargando && <p role="status">Cargando biblioteca…</p>}
      {error && <EstadoMensaje tipo="error" titulo="No se pudo cargar la biblioteca" descripcion={error} />}

      {!cargando && !error && visibles.length === 0 && (
        <EstadoMensaje
          titulo={filtro === "instalados" ? "Aún no tienes juegos instalados" : "No hay juegos con este filtro"}
          accion={<Link to="/catalogo">Explorar el catálogo</Link>}
        />
      )}

      <ul className="lista-biblioteca">
        {visibles.map((e) => (
          <li key={e.juego.slug} className={e.instalado?.hidden ? "oculto" : ""}>
            <div className="biblioteca-cabecera">
              <div className="miniatura" style={{ background: e.juego.coverColor }} aria-hidden="true" />
              <div>
                <Link to={`/juegos/${e.juego.slug}`}><strong>{e.juego.title}</strong></Link>
                <p className="texto-secundario">
                  {e.instalado
                    ? `Instalado · ${e.instalado.installedVersion} · ${formatBytes(e.instalado.sizeOnDiskBytes)}`
                    : `No instalado · ${formatBytes(e.juego.sizeBytes)}`}
                  {e.instalado?.hidden && " · Oculto"}
                </p>
                {e.instalado && e.instalado.installedVersion !== e.instalado.latestVersion && (
                  <p className="texto-aviso">Actualización disponible: {e.instalado.latestVersion}</p>
                )}
              </div>
            </div>

            {e.juego.catalogStatus === "withdrawn" && e.instalado && !avisosCerrados.has(e.juego.slug) && (
              <div className="banda-aviso" role="alert">
                <p>
                  Este juego se ha retirado del catálogo. Tu copia local sigue en el equipo.
                  No se volverá a descargar.
                </p>
                <div className="fila-acciones">
                  <button type="button" onClick={() => setAvisosCerrados(new Set(avisosCerrados).add(e.juego.slug))}>
                    Conservar copia local
                  </button>
                  <button type="button" className="boton-secundario" onClick={() => quitar(e)}>
                    Desinstalar
                  </button>
                </div>
              </div>
            )}

            {e.instalado && (
              <div className="fila-acciones">
                <button type="button" disabled title={MOTIVO_JUGAR_PENDIENTE}>Jugar</button>
                <button type="button" className="boton-secundario" onClick={() => alternarFavorito(e)}>
                  {e.instalado.favorite ? "Quitar de favoritos" : "Favorito"}
                </button>
                <button type="button" className="boton-secundario" onClick={() => alternarOculto(e)}>
                  {e.instalado.hidden ? "Mostrar" : "Ocultar"}
                </button>
                {e.juego.catalogStatus === "listed" && (
                  <button type="button" className="boton-secundario" onClick={() => quitar(e)}>
                    Desinstalar
                  </button>
                )}
              </div>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}
