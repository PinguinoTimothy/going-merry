import type { InstalledGame, InstallEvent } from "../domain/types";
import { historial, instalados } from "./mocks/data";

/** Servicio de biblioteca local. Datos simulados en esta fase. */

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
