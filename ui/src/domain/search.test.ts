import { describe, it, expect } from "vitest";
import { filtrarJuegos, normalizar } from "./search";
import { juegos } from "../services/mocks/data";

describe("normalizar", () => {
  it("ignora mayúsculas y tildes", () => {
    expect(normalizar("Ángel Pingüino")).toBe("angel pinguino");
  });
});

describe("filtrarJuegos", () => {
  it("encuentra un juego por nombre sin distinguir tildes ni mayúsculas", () => {
    const r = filtrarJuegos(juegos, { texto: "ORBITÁL" });
    expect(r.map((j) => j.slug)).toEqual(["orbital-drift"]);
  });

  it("nunca devuelve juegos retirados, aunque coincidan", () => {
    const r = filtrarJuegos(juegos, { texto: "rail" });
    expect(r).toHaveLength(0);
  });

  it("combina filtros de plataforma y licencia", () => {
    const r = filtrarJuegos(juegos, { texto: "", plataforma: "macos", licencia: "freeware" });
    expect(r.map((j) => j.slug)).toEqual(["pixel-harbor"]);
  });

  it("filtra por género", () => {
    const r = filtrarJuegos(juegos, { texto: "", genero: "Mesa" });
    expect(r.map((j) => j.slug)).toEqual(["ember-chess"]);
  });
});
