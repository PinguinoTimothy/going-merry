import type { Settings } from "../domain/types";
import { ajustes, espacioLibreBytes } from "./mocks/data";

/** Servicio de configuración y de almacenamiento. Datos simulados. */

export async function obtenerAjustes(): Promise<Settings> {
  return structuredClone(ajustes);
}

export async function guardarAjustes(cambios: Partial<Settings>): Promise<Settings> {
  Object.assign(ajustes, cambios);
  return structuredClone(ajustes);
}

export async function espacioLibre(): Promise<number> {
  return espacioLibreBytes;
}
