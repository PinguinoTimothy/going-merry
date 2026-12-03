import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DownloadItem, DownloadState } from "../domain/types";
import { descargas } from "./mocks/data";

/**
 * Servicio de descargas.
 *
 * Dentro de la aplicación de escritorio llama a los comandos del núcleo y
 * recibe sus cambios por el evento `descargas-cambio`. En el navegador y en
 * las pruebas usa datos simulados, para poder trabajar sin Tauri.
 */

/** Forma que devuelve `descargas_listar` y que llega en cada evento de cambio. */
export interface DescargaVista {
  id: number;
  slug: string;
  title: string;
  state: DownloadState;
  bytesDone: number;
  bytesTotal: number;
  bytesPerSecond: number;
  installDir: string;
  errorMessage: string | null;
}

export const EVENTO_CAMBIO = "descargas-cambio";

function enTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/** Convierte la vista del núcleo al tipo de dominio de la interfaz. */
export function aDescarga(vista: DescargaVista): DownloadItem {
  const item: DownloadItem = {
    id: String(vista.id),
    slug: vista.slug,
    title: vista.title,
    state: vista.state,
    bytesDone: vista.bytesDone,
    bytesTotal: vista.bytesTotal,
    bytesPerSecond: vista.bytesPerSecond,
    installDir: vista.installDir,
  };
  if (vista.errorMessage) item.errorMessage = vista.errorMessage;
  return item;
}

function idNumerico(id: string): number {
  const valor = Number(id);
  if (!Number.isInteger(valor)) throw new Error(`identificador de descarga no válido: ${id}`);
  return valor;
}

function buscar(id: string): DownloadItem | undefined {
  return descargas.find((d) => d.id === id);
}

export async function listarDescargas(): Promise<DownloadItem[]> {
  if (!enTauri()) return structuredClone(descargas);
  const vistas = await invoke<DescargaVista[]>("descargas_listar");
  return vistas.map(aDescarga);
}

/** Encola la descarga de un juego. El núcleo valida la autorización y el archivo. */
export async function encolarDescarga(params: {
  slug: string;
  title: string;
  sizeBytes: number;
}): Promise<void> {
  if (enTauri()) {
    await invoke<number>("descargas_encolar", { slug: params.slug });
    return;
  }
  const item: DownloadItem = {
    id: `dl-${descargas.length + 1}-${params.slug}`,
    slug: params.slug,
    title: params.title,
    state: "queued",
    bytesDone: 0,
    bytesTotal: params.sizeBytes,
    bytesPerSecond: 0,
    installDir: "",
  };
  descargas.push(item);
}

export async function pausarDescarga(id: string): Promise<void> {
  if (enTauri()) {
    await invoke("descargas_pausar", { id: idNumerico(id) });
    return;
  }
  const d = buscar(id);
  if (d && (d.state === "running" || d.state === "queued")) {
    d.state = "paused";
    d.bytesPerSecond = 0;
  }
}

export async function reanudarDescarga(id: string): Promise<void> {
  if (enTauri()) {
    await invoke("descargas_reanudar", { id: idNumerico(id) });
    return;
  }
  const d = buscar(id);
  if (d && d.state === "paused") {
    d.state = "queued";
  }
}

export async function cancelarDescarga(id: string): Promise<void> {
  if (enTauri()) {
    await invoke("descargas_cancelar", { id: idNumerico(id) });
    return;
  }
  const d = buscar(id);
  if (d && d.state !== "completed") {
    d.state = "cancelled";
    d.bytesPerSecond = 0;
  }
}

export async function reintentarDescarga(id: string): Promise<void> {
  if (enTauri()) {
    await invoke("descargas_reintentar", { id: idNumerico(id) });
    return;
  }
  const d = buscar(id);
  if (d && (d.state === "failed" || d.state === "cancelled")) {
    d.state = "queued";
    delete d.errorMessage;
    d.bytesDone = 0;
  }
}

/**
 * Recibe cada cambio de descarga que emite el núcleo. Devuelve la función que
 * deja de escuchar. Fuera de Tauri no hay cambios que recibir.
 */
export async function suscribirCambios(alCambiar: (item: DownloadItem) => void): Promise<() => void> {
  if (!enTauri()) return () => {};
  return listen<DescargaVista>(EVENTO_CAMBIO, (evento) => alCambiar(aDescarga(evento.payload)));
}
