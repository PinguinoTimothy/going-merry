import { create } from "zustand";
import type { AppNotification } from "../domain/types";
import {
  eliminarNotificacion,
  listarNotificaciones,
  marcarLeida,
  marcarTodasLeidas,
  vaciarNotificaciones,
} from "../services/notifications";

interface EstadoNotificaciones {
  items: AppNotification[];
  cargar: () => Promise<void>;
  marcarLeida: (id: string) => Promise<void>;
  marcarTodas: () => Promise<void>;
  eliminar: (id: string) => Promise<void>;
  vaciar: () => Promise<void>;
}

export const useNotificaciones = create<EstadoNotificaciones>((set) => {
  const recargar = async () => set({ items: await listarNotificaciones() });

  return {
    items: [],
    cargar: recargar,
    marcarLeida: async (id) => {
      await marcarLeida(id);
      await recargar();
    },
    marcarTodas: async () => {
      await marcarTodasLeidas();
      await recargar();
    },
    eliminar: async (id) => {
      await eliminarNotificacion(id);
      await recargar();
    },
    vaciar: async () => {
      await vaciarNotificaciones();
      await recargar();
    },
  };
});

export function noLeidas(items: AppNotification[]): number {
  return items.filter((n) => !n.read).length;
}
