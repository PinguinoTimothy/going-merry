import { useMemo, useState } from "react";
import { TarjetaJuego } from "../../components/TarjetaJuego";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { ETIQUETA_PLATAFORMA } from "../../components/formato";
import type { Game } from "../../domain/types";
import { listarJuegos } from "../../services/catalog";
import { useCargar } from "../../hooks/useCargar";

type Categoria = "todos" | "genero" | "plataforma" | "licencia";
type Orden = "nombre" | "novedad" | "tamano";

const CATEGORIAS: { valor: Categoria; etiqueta: string }[] = [
  { valor: "todos", etiqueta: "Todos" },
  { valor: "genero", etiqueta: "Por género" },
  { valor: "plataforma", etiqueta: "Por plataforma" },
  { valor: "licencia", etiqueta: "Por licencia" },
];

function ordenar(lista: Game[], orden: Orden): Game[] {
  const copia = [...lista];
  switch (orden) {
    case "nombre":
      return copia.sort((a, b) => a.title.localeCompare(b.title, "es"));
    case "novedad":
      return copia.sort((a, b) => b.releaseDate.localeCompare(a.releaseDate));
    case "tamano":
      return copia.sort((a, b) => a.sizeBytes - b.sizeBytes);
  }
}

/** Agrupa los juegos por una clave. Un juego puede aparecer en varios grupos. */
function agrupar(lista: Game[], categoria: Categoria): [string, Game[]][] {
  if (categoria === "todos") return [["Todos los juegos", lista]];
  const grupos = new Map<string, Game[]>();
  for (const juego of lista) {
    const claves =
      categoria === "genero"
        ? juego.genres
        : categoria === "plataforma"
          ? juego.platforms.map((p) => ETIQUETA_PLATAFORMA[p])
          : [juego.license.name];
    for (const clave of claves) {
      const grupo = grupos.get(clave) ?? [];
      grupo.push(juego);
      grupos.set(clave, grupo);
    }
  }
  return [...grupos.entries()].sort(([a], [b]) => a.localeCompare(b, "es"));
}

export function CatalogPage() {
  const juegos = useCargar(listarJuegos);
  const [categoria, setCategoria] = useState<Categoria>("todos");
  const [orden, setOrden] = useState<Orden>("nombre");

  const visibles = useMemo(
    () => (juegos.datos ?? []).filter((j) => j.catalogStatus === "listed"),
    [juegos.datos],
  );
  const grupos = useMemo(
    () => agrupar(ordenar(visibles, orden), categoria),
    [visibles, orden, categoria],
  );
  return (
    <div className="pagina">
      <h1>Catálogo</h1>

      <div className="fila-controles">
        <div role="tablist" aria-label="Categorías" className="pestanas">
          {CATEGORIAS.map((c) => (
            <button
              key={c.valor}
              role="tab"
              type="button"
              aria-selected={categoria === c.valor}
              onClick={() => setCategoria(c.valor)}
            >
              {c.etiqueta}
            </button>
          ))}
        </div>
        <label>
          Ordenar por
          <select value={orden} onChange={(e) => setOrden(e.target.value as Orden)}>
            <option value="nombre">Nombre</option>
            <option value="novedad">Novedad</option>
            <option value="tamano">Tamaño</option>
          </select>
        </label>
      </div>

      {juegos.cargando && <p role="status">Cargando catálogo…</p>}
      {juegos.error && (
        <EstadoMensaje tipo="error" titulo="No se pudo cargar el catálogo" descripcion={juegos.error} accion={<button onClick={juegos.recargar}>Reintentar</button>} />
      )}
      {juegos.datos && visibles.length === 0 && (
        <EstadoMensaje titulo="El catálogo está vacío" descripcion="Cuando haya juegos autorizados, aparecerán aquí." />
      )}

      {grupos.map(([titulo, lista]) => (
        <section key={titulo} aria-label={titulo}>
          {categoria !== "todos" && <h2>{titulo}</h2>}
          <div className="cuadricula">
            {lista.map((j) => (
              <TarjetaJuego key={`${titulo}-${j.slug}`} juego={j} />
            ))}
          </div>
        </section>
      ))}

    </div>
  );
}
