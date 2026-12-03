import { describe, it, expect } from "vitest";
import {
  cambiarCarpetaInstalacion,
  obtenerCarpetaInstalacion,
  puedeElegirCarpetaInstalacion,
} from "./settings";

describe("carpeta de instalación fuera de la aplicación de escritorio", () => {
  it("no se puede elegir y lo indica", () => {
    expect(puedeElegirCarpetaInstalacion()).toBe(false);
  });

  it("muestra la carpeta simulada como carpeta por defecto", async () => {
    const carpeta = await obtenerCarpetaInstalacion();
    expect(carpeta.elegida).toBe(false);
    expect(carpeta.ruta).toBeTruthy();
  });

  it("no finge guardar: rechaza el cambio con el motivo", async () => {
    await expect(cambiarCarpetaInstalacion("C:\\Juegos")).rejects.toThrow(
      /aplicación de escritorio/,
    );
  });
});
