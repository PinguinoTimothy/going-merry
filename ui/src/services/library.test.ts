import { describe, expect, it } from "vitest";
import { listarJuegosInstalados } from "./library";
import { instalados, juegos } from "./mocks/data";

describe("listarJuegosInstalados (sin escritorio)", () => {
  it("devuelve los instalados simulados con el título del catálogo", async () => {
    const lista = await listarJuegosInstalados();

    expect(lista).toHaveLength(instalados.length);
    for (const entrada of lista) {
      const juego = juegos.find((j) => j.slug === entrada.slug);
      expect(entrada.title).toBe(juego?.title ?? entrada.slug);
      expect(entrada.installPath).toBe(instalados.find((i) => i.slug === entrada.slug)?.installPath);
    }
  });
});
