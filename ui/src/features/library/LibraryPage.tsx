import { useMemo } from "react";
import { Link } from "react-router";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { useCargar } from "../../hooks/useCargar";
import { listarJuegos } from "../../services/catalog";
import { listarJuegosInstalados } from "../../services/library";
import { MOTIVO_JUGAR_PENDIENTE } from "../game-page/accion";

/**
 * Biblioteca: juegos instalados en este equipo. Por ahora solo muestra lo que el
 * núcleo sabe: título y carpeta. Un juego retirado que sigue instalado muestra su aviso.
 */
export function LibraryPage() {
  const juegos = useCargar(listarJuegos);
  const instalados = useCargar(listarJuegosInstalados);

  const entradas = useMemo(() => {
    const porSlug = new Map((juegos.datos ?? []).map((j) => [j.slug, j]));
    return (instalados.datos ?? []).map((instalado) => ({
      instalado,
      juego: porSlug.get(instalado.slug),
    }));
  }, [juegos.datos, instalados.datos]);

  const cargando = juegos.cargando || instalados.cargando;
  const error = juegos.error ?? instalados.error;

  return (
    <div className="pagina">
      <h1>Biblioteca</h1>

      {cargando && <p role="status">Cargando biblioteca…</p>}
      {error && <EstadoMensaje tipo="error" titulo="No se pudo cargar la biblioteca" descripcion={error} />}

      {!cargando && !error && entradas.length === 0 && (
        <EstadoMensaje
          titulo="Aún no tienes juegos instalados"
          accion={<Link to="/catalogo">Explorar el catálogo</Link>}
        />
      )}

      <ul className="lista-biblioteca">
        {entradas.map(({ instalado, juego }) => (
          <li key={instalado.slug}>
            <div className="biblioteca-cabecera">
              <div className="miniatura" style={{ background: juego?.coverColor }} aria-hidden="true" />
              <div>
                <Link to={`/juegos/${instalado.slug}`}>
                  <strong>{instalado.title}</strong>
                </Link>
                <p className="texto-secundario">Instalado en {instalado.installPath}</p>
              </div>
            </div>

            {juego?.catalogStatus === "withdrawn" && (
              <div className="banda-aviso" role="alert">
                <p>
                  Este juego se ha retirado del catálogo. Tu copia local sigue en el equipo.
                  No se volverá a descargar.
                </p>
              </div>
            )}

            <div className="fila-acciones">
              <button type="button" disabled title={MOTIVO_JUGAR_PENDIENTE}>
                Jugar
              </button>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}
