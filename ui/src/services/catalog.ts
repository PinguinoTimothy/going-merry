import { invoke } from "@tauri-apps/api/core";
import type { Game, LicenseCode, Platform } from "../domain/types";
import { juegos as juegosSimulados } from "./mocks/data";

/**
 * Servicio de catálogo.
 *
 * Dentro de la aplicación de escritorio llama a los comandos del núcleo.
 * En el navegador y en las pruebas usa datos simulados, para poder trabajar
 * sin Tauri.
 */

/** Forma que devuelve el comando `catalogo_listar` / `catalogo_obtener`. */
export interface JuegoVista {
  slug: string;
  title: string;
  publisher: string;
  version: string;
  sizeBytes: number;
  releaseDate: string;
  description: string;
  genres: string[];
  tags: string[];
  platforms: Platform[];
  license: LicenseCode;
  requirements: { minimum: string; recommended: string };
  sourceName: string;
  agreementRef: string;
  listed: boolean;
  reason: string | null;
}

const NOMBRE_LICENCIA: Record<LicenseCode, string> = {
  freeware: "Freeware",
  open_source: "Código abierto",
  own_title: "Título propio",
  publisher_agreement: "Acuerdo con editor",
};

function enTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Color estable derivado del identificador, para portadas sin imagen. */
export function colorDe(texto: string, saturacion = 55, luminosidad = 38): string {
  let hash = 0;
  for (const c of texto) hash = (hash * 31 + c.charCodeAt(0)) >>> 0;
  return `hsl(${hash % 360} ${saturacion}% ${luminosidad}%)`;
}

/** Convierte la vista del núcleo al tipo de dominio de la interfaz. */
export function aJuego(vista: JuegoVista): Game {
  const juego: Game = {
    slug: vista.slug,
    title: vista.title,
    publisher: vista.publisher,
    version: vista.version,
    sizeBytes: vista.sizeBytes,
    releaseDate: vista.releaseDate,
    description: vista.description,
    genres: vista.genres,
    tags: vista.tags,
    platforms: vista.platforms,
    license: {
      code: vista.license,
      name: NOMBRE_LICENCIA[vista.license],
      permitsRedistribution: true,
    },
    origin: {
      sourceName: vista.sourceName,
      publisher: vista.publisher,
      agreementRef: vista.agreementRef,
    },
    requirements: vista.requirements,
    coverColor: colorDe(vista.slug),
    screenshotColors: [colorDe(`${vista.slug}-1`, 45, 30), colorDe(`${vista.slug}-2`, 60, 50)],
    authorized: vista.listed,
    catalogStatus: vista.listed ? "listed" : "withdrawn",
  };
  if (!vista.listed && vista.reason) {
    juego.unauthorizedReason = vista.reason;
  }
  return juego;
}

export async function listarJuegos(): Promise<Game[]> {
  if (enTauri()) {
    const vistas = await invoke<JuegoVista[]>("catalogo_listar");
    return vistas.map(aJuego);
  }
  return structuredClone(juegosSimulados);
}

export async function obtenerJuego(slug: string): Promise<Game | undefined> {
  if (enTauri()) {
    const vista = await invoke<JuegoVista | null>("catalogo_obtener", { slug });
    return vista ? aJuego(vista) : undefined;
  }
  const juego = juegosSimulados.find((j) => j.slug === slug);
  return juego ? structuredClone(juego) : undefined;
}
