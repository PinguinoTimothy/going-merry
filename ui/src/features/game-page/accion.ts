import type { DownloadState, Game, InstalledGame } from "../../domain/types";

export type AccionPrincipal =
  | { tipo: "instalar"; habilitado: boolean; motivo?: string }
  | { tipo: "actualizar"; habilitado: boolean; motivo?: string }
  | { tipo: "jugar"; habilitado: boolean; motivo?: string }
  | { tipo: "en_curso"; habilitado: false; motivo: string }
  | { tipo: "no_disponible"; habilitado: false; motivo: string };

/** Margen de espacio: la descarga y la extracción pueden ocupar varias veces el archivo. */
export const FACTOR_ESPACIO = 2;

export const MOTIVO_JUGAR_PENDIENTE =
  "El lanzamiento de juegos llega con la fase de biblioteca.";

export const MOTIVO_INSTALADA =
  "El juego ya está instalado. Jugarlo desde la biblioteca todavía no está disponible.";

export const MOTIVO_DESCARGADA =
  "El archivo está descargado. La verificación y la instalación llegan con la fase 6.";

export const MOTIVO_FALLIDA =
  "La última descarga falló. Reinténtala desde la lista de descargas.";

/**
 * Decide la acción principal de la ficha. Regla central del plan: un juego
 * sin autorización vigente no se puede instalar ni actualizar, y el motivo
 * siempre se muestra al usuario.
 */
export function accionPrincipal(params: {
  juego: Game;
  instalado: InstalledGame | undefined;
  descargaActiva: boolean;
  /** Estado de la descarga más reciente del juego, si existe y no está activa. */
  estadoDescarga?: DownloadState | undefined;
  espacioLibreBytes: number;
}): AccionPrincipal {
  const { juego, instalado, descargaActiva, estadoDescarga, espacioLibreBytes } = params;

  if (juego.catalogStatus === "withdrawn") {
    if (instalado) {
      return { tipo: "jugar", habilitado: false, motivo: MOTIVO_JUGAR_PENDIENTE };
    }
    return {
      tipo: "no_disponible",
      habilitado: false,
      motivo: juego.unauthorizedReason ?? "Este juego ya no está disponible.",
    };
  }

  if (descargaActiva) {
    return { tipo: "en_curso", habilitado: false, motivo: "Hay una descarga de este juego en curso." };
  }

  // Una descarga terminada o fallida ocupa el juego hasta que el usuario la gestione.
  if (estadoDescarga === "downloaded") {
    return { tipo: "no_disponible", habilitado: false, motivo: MOTIVO_DESCARGADA };
  }
  if (estadoDescarga === "installed") {
    return { tipo: "no_disponible", habilitado: false, motivo: MOTIVO_INSTALADA };
  }
  if (estadoDescarga === "failed") {
    return { tipo: "no_disponible", habilitado: false, motivo: MOTIVO_FALLIDA };
  }

  if (!juego.authorized) {
    const motivo = juego.unauthorizedReason ?? "Este juego no tiene autorización vigente.";
    if (instalado) {
      return { tipo: "jugar", habilitado: false, motivo: MOTIVO_JUGAR_PENDIENTE };
    }
    return { tipo: "instalar", habilitado: false, motivo };
  }

  if (instalado) {
    if (instalado.installedVersion !== instalado.latestVersion) {
      return { tipo: "actualizar", habilitado: true };
    }
    return { tipo: "jugar", habilitado: false, motivo: MOTIVO_JUGAR_PENDIENTE };
  }

  if (espacioLibreBytes < juego.sizeBytes * FACTOR_ESPACIO) {
    return {
      tipo: "instalar",
      habilitado: false,
      motivo: "No hay espacio libre suficiente en el disco seleccionado.",
    };
  }

  return { tipo: "instalar", habilitado: true };
}
