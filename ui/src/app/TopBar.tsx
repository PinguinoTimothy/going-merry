import { useState, type FormEvent } from "react";
import { useNavigate } from "react-router";

/** Barra superior con el buscador global. Navega a /buscar con el texto como parámetro. */
export function TopBar() {
  const navegar = useNavigate();
  const [texto, setTexto] = useState("");

  function enviar(evento: FormEvent<HTMLFormElement>) {
    evento.preventDefault();
    const q = texto.trim();
    navegar(q ? `/buscar?q=${encodeURIComponent(q)}` : "/buscar");
  }

  return (
    <header className="barra-superior">
      <form role="search" onSubmit={enviar} className="formulario-busqueda">
        <label htmlFor="busqueda-global" className="sr-only">
          Buscar juegos
        </label>
        <input
          id="busqueda-global"
          type="search"
          placeholder="Buscar por nombre…"
          value={texto}
          onChange={(e) => setTexto(e.target.value)}
        />
        <button type="submit">Buscar</button>
      </form>
    </header>
  );
}
