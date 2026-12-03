import { NavLink } from "react-router";
import { descargasActivas, useDescargas } from "../store/downloads";
import { noLeidas, useNotificaciones } from "../store/notifications";
import { useUi } from "../store/ui";

interface Elemento {
  ruta: string;
  etiqueta: string;
  icono: string;
  contador?: number;
}

/** Navegación lateral persistente. Se puede contraer a iconos. */
export function Sidebar() {
  const contraida = useUi((s) => s.barraLateralContraida);
  const alternar = useUi((s) => s.alternarBarraLateral);
  const descargas = useDescargas((s) => s.items);
  const notificaciones = useNotificaciones((s) => s.items);

  const elementos: Elemento[] = [
    { ruta: "/", etiqueta: "Inicio", icono: "⌂" },
    { ruta: "/catalogo", etiqueta: "Catálogo", icono: "▦" },
    { ruta: "/descargas", etiqueta: "Descargas", icono: "⇩", contador: descargasActivas(descargas) },
    { ruta: "/biblioteca", etiqueta: "Biblioteca", icono: "☰" },
    { ruta: "/notificaciones", etiqueta: "Notificaciones", icono: "✉", contador: noLeidas(notificaciones) },
    { ruta: "/configuracion", etiqueta: "Configuración", icono: "⚙" },
  ];

  return (
    <nav className={`barra-lateral ${contraida ? "contraida" : ""}`} aria-label="Principal">
      <button
        type="button"
        className="boton-icono"
        onClick={alternar}
        aria-expanded={!contraida}
        aria-label={contraida ? "Expandir menú" : "Contraer menú"}
      >
        ≡
      </button>
      <ul>
        {elementos.map((el) => (
          <li key={el.ruta}>
            <NavLink to={el.ruta} end={el.ruta === "/"} className="enlace-nav">
              <span aria-hidden="true" className="icono-nav">{el.icono}</span>
              <span className="etiqueta-nav">{el.etiqueta}</span>
              {el.contador !== undefined && el.contador > 0 && (
                <span className="contador" aria-label={`${el.contador} pendientes`}>
                  {el.contador}
                </span>
              )}
            </NavLink>
          </li>
        ))}
      </ul>
    </nav>
  );
}
