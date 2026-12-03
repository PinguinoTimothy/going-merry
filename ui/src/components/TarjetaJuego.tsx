import { Link } from "react-router";
import type { Game } from "../domain/types";
import { ETIQUETA_PLATAFORMA } from "./formato";
import { LicenciaBadge } from "./LicenciaBadge";

/** Tarjeta de catálogo. La portada es un color, no una imagen remota. */
export function TarjetaJuego({ juego }: { juego: Game }) {
  return (
    <Link to={`/juegos/${juego.slug}`} className="tarjeta-juego">
      <div className="tarjeta-portada" style={{ background: juego.coverColor }} aria-hidden="true" />
      <div className="tarjeta-cuerpo">
        <h3>{juego.title}</h3>
        <p className="texto-secundario">{juego.publisher}</p>
        <p className="texto-secundario">
          {juego.platforms.map((p) => ETIQUETA_PLATAFORMA[p]).join(" · ")}
        </p>
        <LicenciaBadge licencia={juego.license} />
      </div>
    </Link>
  );
}
