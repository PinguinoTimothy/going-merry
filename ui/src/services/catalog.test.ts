import { describe, it, expect } from "vitest";
import { aJuego, colorDe, type JuegoVista } from "./catalog";

const vistaBase: JuegoVista = {
  slug: "ember-chess",
  title: "Ember Chess",
  publisher: "Brasa Juegos",
  version: "3.2.0",
  sizeBytes: 856084480,
  releaseDate: "2025-11-05",
  description: "Ajedrez.",
  genres: ["Mesa"],
  tags: ["ajedrez"],
  platforms: ["linux"],
  license: "publisher_agreement",
  requirements: { minimum: "2 GB", recommended: "4 GB" },
  sourceName: "Servidor de Brasa",
  agreementRef: "ACU-BRASA-2025-07",
  listed: true,
  reason: null,
};

describe("aJuego", () => {
  it("un juego listado queda autorizado y visible", () => {
    const juego = aJuego(vistaBase);
    expect(juego.authorized).toBe(true);
    expect(juego.catalogStatus).toBe("listed");
    expect(juego.unauthorizedReason).toBeUndefined();
  });

  it("un juego retirado conserva el motivo para mostrarlo", () => {
    const juego = aJuego({
      ...vistaBase,
      listed: false,
      reason: "El titular revocó la autorización.",
    });
    expect(juego.authorized).toBe(false);
    expect(juego.catalogStatus).toBe("withdrawn");
    expect(juego.unauthorizedReason).toBe("El titular revocó la autorización.");
  });

  it("traduce el código de licencia a su nombre visible", () => {
    expect(aJuego(vistaBase).license).toEqual({
      code: "publisher_agreement",
      name: "Acuerdo con editor",
      permitsRedistribution: true,
    });
  });

  it("la fuente de origen viene del índice", () => {
    expect(aJuego(vistaBase).origin.sourceName).toBe("Servidor de Brasa");
  });
});

describe("colorDe", () => {
  it("es estable para el mismo texto", () => {
    expect(colorDe("orbital-drift")).toBe(colorDe("orbital-drift"));
  });

  it("distingue textos distintos", () => {
    expect(colorDe("orbital-drift")).not.toBe(colorDe("pixel-harbor"));
  });
});
