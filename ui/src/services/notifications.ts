import type { AppNotification, ErrorEntry } from "../domain/types";
import { notificaciones, registroErrores } from "./mocks/data";

/** Servicio de notificaciones y registro de errores. Datos simulados. */

export async function listarNotificaciones(): Promise<AppNotification[]> {
  return structuredClone(notificaciones);
}

export async function marcarLeida(id: string): Promise<void> {
  const n = notificaciones.find((x) => x.id === id);
  if (n) n.read = true;
}

export async function marcarTodasLeidas(): Promise<void> {
  notificaciones.forEach((n) => (n.read = true));
}

export async function eliminarNotificacion(id: string): Promise<void> {
  const indice = notificaciones.findIndex((x) => x.id === id);
  if (indice !== -1) notificaciones.splice(indice, 1);
}

export async function vaciarNotificaciones(): Promise<void> {
  notificaciones.length = 0;
}

export async function listarErrores(): Promise<ErrorEntry[]> {
  return structuredClone(registroErrores);
}
