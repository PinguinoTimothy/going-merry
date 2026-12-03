import { Link } from "react-router";
import { TarjetaJuego } from "../../components/TarjetaJuego";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { ProgresoBarra } from "../../components/ProgresoBarra";
import { formatBytes } from "../../components/formato";
import { listarJuegos } from "../../services/catalog";
import { listarInstalados } from "../../services/library";
import { useCargar } from "../../hooks/useCargar";
import { useDescargas } from "../../store/downloads";
import { useAjustes } from "../../store/settings";
import { DIAS_CATALOGO_OBSOLETO, diasDesde } from "./antiguedad";

export function HomePage() {
  const juegos = useCargar(listarJuegos);
  const instalados = useCargar(listarInstalados);
  const descargas = useDescargas((s) => s.items);
  const ajustes = useAjustes((s) => s.ajustes);

  const visibles = juegos.datos?.filter((j) => j.catalogStatus === "listed") ?? [];
  const novedades = [...visibles]
    .sort((a, b) => b.releaseDate.localeCompare(a.releaseDate))
    .slice(0, 4);
  const continuar = descargas.filter((d) =>
    ["running", "paused", "queued"].includes(d.state),
  );
  const actualizables = (instalados.datos ?? []).filter(
    (i) => i.installedVersion !== i.latestVersion,
  );
  const biblioteca = [...(instalados.datos ?? [])]
    .sort((a, b) => b.installedAt.localeCompare(a.installedAt))
    .slice(0, 4);

  const dias = ajustes ? diasDesde(ajustes.indexSignedAt) : 0;
  const catalogoObsoleto = dias > DIAS_CATALOGO_OBSOLETO;

  return (
    <div className="pagina">
      <h1>Inicio</h1>

      {catalogoObsoleto && (
        <div className="banda-aviso" role="status">
          El catálogo tiene {dias} días. Comprueba si hay una versión más reciente.
        </div>
      )}

      <section aria-labelledby="titulo-continuar">
        <h2 id="titulo-continuar">Continuar</h2>
        {continuar.length === 0 ? (
          <EstadoMensaje titulo="No hay descargas en curso" />
        ) : (
          <ul className="lista-simple">
            {continuar.map((d) => (
              <li key={d.id}>
                <Link to="/descargas">{d.title}</Link>
                <ProgresoBarra
                  valor={d.bytesDone}
                  total={d.bytesTotal}
                  etiqueta={`Progreso de ${d.title}`}
                />
                <span className="texto-secundario">
                  {formatBytes(d.bytesDone)} de {formatBytes(d.bytesTotal)}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section aria-labelledby="titulo-novedades">
        <h2 id="titulo-novedades">Novedades</h2>
        {juegos.cargando && <p role="status">Cargando catálogo…</p>}
        {juegos.error && (
          <EstadoMensaje tipo="error" titulo="No se pudo cargar el catálogo" descripcion={juegos.error} />
        )}
        {juegos.datos && novedades.length === 0 && (
          <EstadoMensaje titulo="El catálogo está vacío" />
        )}
        <div className="cuadricula">
          {novedades.map((j) => (
            <TarjetaJuego key={j.slug} juego={j} />
          ))}
        </div>
      </section>

      <section aria-labelledby="titulo-actualizados">
        <h2 id="titulo-actualizados">Actualizaciones disponibles</h2>
        {actualizables.length === 0 ? (
          <EstadoMensaje titulo="Todo está al día" />
        ) : (
          <ul className="lista-simple">
            {actualizables.map((i) => (
              <li key={i.slug}>
                <Link to={`/juegos/${i.slug}`}>{i.slug}</Link>{" "}
                <span className="texto-secundario">
                  {i.installedVersion} → {i.latestVersion}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section aria-labelledby="titulo-biblioteca">
        <h2 id="titulo-biblioteca">Biblioteca reciente</h2>
        {biblioteca.length === 0 ? (
          <EstadoMensaje titulo="Aún no tienes juegos instalados" />
        ) : (
          <ul className="lista-simple">
            {biblioteca.map((i) => (
              <li key={i.slug}>
                <Link to={`/juegos/${i.slug}`}>{i.slug}</Link>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
