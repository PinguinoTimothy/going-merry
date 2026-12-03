import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "../domain/types";
import { ajustes, espacioLibreBytes } from "./mocks/data";

/**
 * Servicio de configuración y de almacenamiento.
 *
 * La carpeta de instalación llama a los comandos del núcleo dentro de la
 * aplicación de escritorio. Fuera de ella no guarda nada: muestra el motivo.
 * El resto de ajustes sigue siendo simulado.
 */

const MENSAJE_SIN_ESCRITORIO =
  "Elegir la carpeta de instalación necesita la aplicación de escritorio. En el navegador no se guarda nada.";

/** Carpeta de instalación tal como la ve la interfaz. */
export interface CarpetaInstalacion {
  /** Ruta que se usará al instalar. `null` si el sistema no ofrece una carpeta por defecto. */
  ruta: string | null;
  /** `true` si el usuario la eligió. `false` significa que es la de por defecto. */
  elegida: boolean;
}

interface AjustesVistaIpc {
  carpetaInstalacion: string | null;
  carpetaElegida: boolean;
}

function enTauri(): boolean {
  return "__TAURI_INTERNALS__" in window;
}

/** Indica si la carpeta de instalación puede elegirse en este entorno. */
export function puedeElegirCarpetaInstalacion(): boolean {
  return enTauri();
}

function aCarpeta(vista: AjustesVistaIpc): CarpetaInstalacion {
  return { ruta: vista.carpetaInstalacion, elegida: vista.carpetaElegida };
}

export async function obtenerCarpetaInstalacion(): Promise<CarpetaInstalacion> {
  if (!enTauri()) {
    return { ruta: ajustes.defaultInstallDir, elegida: false };
  }
  return aCarpeta(await invoke<AjustesVistaIpc>("ajustes_obtener"));
}

/**
 * Guarda una nueva carpeta de instalación. El núcleo la crea si falta y
 * comprueba que se puede escribir en ella. Si no, rechaza la operación con el motivo.
 */
export async function cambiarCarpetaInstalacion(ruta: string): Promise<CarpetaInstalacion> {
  if (!enTauri()) throw new Error(MENSAJE_SIN_ESCRITORIO);
  return aCarpeta(await invoke<AjustesVistaIpc>("ajustes_cambiar_carpeta_instalacion", { ruta }));
}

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
