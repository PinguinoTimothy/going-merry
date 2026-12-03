import { create } from "zustand";

/** Estado puramente de interfaz: no se persiste ni afecta a reglas de negocio. */
interface EstadoUi {
  barraLateralContraida: boolean;
  alternarBarraLateral: () => void;
}

export const useUi = create<EstadoUi>((set) => ({
  barraLateralContraida: false,
  alternarBarraLateral: () =>
    set((s) => ({ barraLateralContraida: !s.barraLateralContraida })),
}));
