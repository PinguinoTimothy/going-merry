import { create } from "zustand";
import type { DownloadItem } from "../domain/types";
import {
  cancelarDescarga,
  encolarDescarga,
  listarDescargas,
  pausarDescarga,
  reanudarDescarga,
  reintentarDescarga,
  suscribirCambios,
} from "../services/downloads";

interface EstadoDescargas {
  items: DownloadItem[];
  /** Último motivo de rechazo de una orden (por ejemplo, una fuente revocada). */
  ultimoError: string | null;
  cargar: () => Promise<void>;
  escuchar: () => Promise<void>;
  encolar: (params: { slug: string; title: string; sizeBytes: number }) => Promise<void>;
  pausar: (id: string) => Promise<void>;
  reanudar: (id: string) => Promise<void>;
  cancelar: (id: string) => Promise<void>;
  reintentar: (id: string) => Promise<void>;
}

function mensajeDe(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}

/** Sustituye la descarga con el mismo identificador, o la añade si es nueva. */
function fusionar(items: DownloadItem[], cambio: DownloadItem): DownloadItem[] {
  const existe = items.some((d) => d.id === cambio.id);
  return existe ? items.map((d) => (d.id === cambio.id ? cambio : d)) : [...items, cambio];
}

export const useDescargas = create<EstadoDescargas>((set) => {
  const recargar = async () => set({ items: await listarDescargas() });

  // Las órdenes siempre refrescan la lista: si el núcleo la rechaza, el motivo queda visible.
  const orden = async (accion: () => Promise<void>) => {
    set({ ultimoError: null });
    try {
      await accion();
    } catch (error) {
      set({ ultimoError: mensajeDe(error) });
    }
    await recargar();
  };

  // Se suscribe una sola vez aunque la aplicación monte el layout dos veces (modo estricto).
  let suscripcion: Promise<void> | null = null;

  return {
    items: [],
    ultimoError: null,
    cargar: recargar,
    escuchar: () => {
      suscripcion ??= suscribirCambios((item) =>
        set((s) => ({ items: fusionar(s.items, item) })),
      ).then(() => undefined);
      return suscripcion;
    },
    encolar: (params) => orden(() => encolarDescarga(params)),
    pausar: (id) => orden(() => pausarDescarga(id)),
    reanudar: (id) => orden(() => reanudarDescarga(id)),
    cancelar: (id) => orden(() => cancelarDescarga(id)),
    reintentar: (id) => orden(() => reintentarDescarga(id)),
  };
});

/** Selectores derivados. */
export function descargasActivas(items: DownloadItem[]): number {
  return items.filter((d) =>
    ["queued", "running", "paused", "verifying", "extracting"].includes(d.state),
  ).length;
}
