import type { Game, LicenseCode, Platform } from "./types";

/** Normaliza texto para comparar: minúsculas y sin tildes ni diacríticos. */
export function normalizar(texto: string): string {
  return texto
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .trim();
}

export interface Filtros {
  texto: string;
  genero?: string;
  plataforma?: Platform;
  etiqueta?: string;
  licencia?: LicenseCode;
}

/**
 * Filtra el catálogo. Los juegos retirados nunca aparecen, aunque la
 * búsqueda coincida: la retirada es inmediata y no depende de la UI.
 */
export function filtrarJuegos(juegos: Game[], filtros: Filtros): Game[] {
  const texto = normalizar(filtros.texto);
  return juegos.filter((juego) => {
    if (juego.catalogStatus === "withdrawn") return false;
    if (texto && !normalizar(juego.title).includes(texto)) return false;
    if (filtros.genero && !juego.genres.includes(filtros.genero)) return false;
    if (filtros.plataforma && !juego.platforms.includes(filtros.plataforma)) return false;
    if (filtros.etiqueta && !juego.tags.includes(filtros.etiqueta)) return false;
    if (filtros.licencia && juego.license.code !== filtros.licencia) return false;
    return true;
  });
}

/** Valores únicos para construir los filtros de la interfaz. */
export function valoresDeFiltro(juegos: Game[]) {
  const visibles = juegos.filter((j) => j.catalogStatus === "listed");
  const unicos = <T>(lista: T[]) => [...new Set(lista)].sort();
  return {
    generos: unicos(visibles.flatMap((j) => j.genres)),
    plataformas: unicos(visibles.flatMap((j) => j.platforms)),
    etiquetas: unicos(visibles.flatMap((j) => j.tags)),
  };
}
