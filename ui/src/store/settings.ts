import { create } from "zustand";
import type { Settings, Theme } from "../domain/types";
import { guardarAjustes, obtenerAjustes } from "../services/settings";

interface EstadoAjustes {
  ajustes: Settings | null;
  cargar: () => Promise<void>;
  actualizar: (cambios: Partial<Settings>) => Promise<void>;
}

/**
 * Resuelve el tema efectivo y lo aplica al documento.
 * "system" consulta la preferencia del sistema; las variables CSS
 * solo se definen para light y dark, nunca dentro de media queries.
 */
export function aplicarTema(tema: Theme): void {
  const efectivo =
    tema === "system"
      ? window.matchMedia("(prefers-color-scheme: dark)").matches
        ? "dark"
        : "light"
      : tema;
  document.documentElement.dataset.theme = efectivo;
}

export const useAjustes = create<EstadoAjustes>((set) => ({
  ajustes: null,
  cargar: async () => {
    const ajustes = await obtenerAjustes();
    aplicarTema(ajustes.theme);
    set({ ajustes });
  },
  actualizar: async (cambios) => {
    const ajustes = await guardarAjustes(cambios);
    if (cambios.theme !== undefined) aplicarTema(ajustes.theme);
    set({ ajustes });
  },
}));
