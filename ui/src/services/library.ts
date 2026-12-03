import { invoke } from "@tauri-apps/api/core";
import type { InstalledGame, InstallEvent, JuegoInstaladoResumen } from "../domain/types";
import { historial, instalados, juegos } from "./mocks/data";

/**
 * Servicio de biblioteca local.
 *
 * `listarJuegosInstalados` llama al núcleo dentro de la aplicación de escritorio.
 * El resto de funciones sigue siendo simulado: favoritos, ocultar, versiones y
 * desinstalar todavía no tienen backend.
 */

function enTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

export async function listarJuegosInstalados(): Promise<JuegoInstaladoResumen[]> {
  if (enTauri()) {
    return invoke<JuegoInstaladoResumen[]>("biblioteca_listar");
  }
  return instalados.map((i) => ({
    slug: i.slug,
    title: juegos.find((j) => j.slug === i.slug)?.title ?? i.slug,
    installPath: i.installPath,
  }));
}

export async function listarInstalados(): Promise<InstalledGame[]> {
  return structuredClone(instalados);
}

export async function listarHistorial(slug: string): Promise<InstallEvent[]> {
  return structuredClone(historial.filter((e) => e.slug === slug));
}

export async function marcarFavorito(slug: string, favorite: boolean): Promise<void> {
  const item = instalados.find((i) => i.slug === slug);
  if (item) item.favorite = favorite;
}

export async function marcarOculto(slug: string, hidden: boolean): Promise<void> {
  const item = instalados.find((i) => i.slug === slug);
  if (item) item.hidden = hidden;
}

/** Desinstala y devuelve true si se eliminó la entrada. */
export async function desinstalar(slug: string): Promise<boolean> {
  const indice = instalados.findIndex((i) => i.slug === slug);
  if (indice === -1) return false;
  instalados.splice(indice, 1);
  return true;
}
