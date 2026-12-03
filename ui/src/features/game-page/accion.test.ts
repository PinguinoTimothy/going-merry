import { describe, it, expect } from "vitest";
import { accionPrincipal, FACTOR_ESPACIO, MOTIVO_JUGAR_PENDIENTE } from "./accion";
import { instalados, juegos } from "../../services/mocks/data";

const GB = 1_000_000_000;
const juego = (slug: string) => {
  const j = juegos.find((x) => x.slug === slug);
  if (!j) throw new Error(`falta ${slug}`);
  return j;
};
const instalado = (slug: string) => instalados.find((x) => x.slug === slug);

describe("accionPrincipal", () => {
  it("un juego sin autorización no se puede instalar y muestra el motivo", () => {
    const a = accionPrincipal({
      juego: juego("lantern-keep"),
      instalado: undefined,
      descargaActiva: false,
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("instalar");
    expect(a.habilitado).toBe(false);
    expect(a.motivo).toContain("renovación");
  });

  it("un juego retirado no instalado no tiene acción de instalación", () => {
    const a = accionPrincipal({
      juego: juego("rail-sim-classic"),
      instalado: undefined,
      descargaActiva: false,
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("no_disponible");
    expect(a.habilitado).toBe(false);
  });

  it("un juego instalado sin autorización sigue jugable sin que se bloquee la copia local", () => {
    const a = accionPrincipal({
      juego: juego("lantern-keep"),
      instalado: { ...instalado("pixel-harbor")!, slug: "lantern-keep" },
      descargaActiva: false,
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("jugar");
    expect(a.motivo).toBe(MOTIVO_JUGAR_PENDIENTE);
  });

  it("ofrece actualizar cuando la versión instalada es anterior y hay autorización", () => {
    const a = accionPrincipal({
      juego: juego("orbital-drift"),
      instalado: instalado("orbital-drift"),
      descargaActiva: false,
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("actualizar");
    expect(a.habilitado).toBe(true);
  });

  it("no permite instalar sin espacio suficiente para descarga y extracción", () => {
    const j = juego("orbital-drift");
    const a = accionPrincipal({
      juego: j,
      instalado: undefined,
      descargaActiva: false,
      espacioLibreBytes: j.sizeBytes * FACTOR_ESPACIO - 1,
    });
    expect(a.tipo).toBe("instalar");
    expect(a.habilitado).toBe(false);
  });

  it("indica que hay una descarga en curso en lugar de ofrecer otra", () => {
    const a = accionPrincipal({
      juego: juego("ember-chess"),
      instalado: undefined,
      descargaActiva: true,
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("en_curso");
  });
});

describe("accionPrincipal con una descarga existente", () => {
  it("una descarga ya descargada no ofrece instalar de nuevo y explica el motivo", () => {
    const a = accionPrincipal({
      juego: juego("ember-chess"),
      instalado: undefined,
      descargaActiva: false,
      estadoDescarga: "downloaded",
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("no_disponible");
    expect(a.habilitado).toBe(false);
    expect(a.motivo).toContain("fase 6");
  });

  it("una descarga fallida indica que se reintente desde la lista", () => {
    const a = accionPrincipal({
      juego: juego("ember-chess"),
      instalado: undefined,
      descargaActiva: false,
      estadoDescarga: "failed",
      espacioLibreBytes: 100 * GB,
    });
    expect(a.habilitado).toBe(false);
    expect(a.motivo).toContain("Reinténtala");
  });

  it("una descarga cancelada no bloquea la instalación", () => {
    const a = accionPrincipal({
      juego: juego("ember-chess"),
      instalado: undefined,
      descargaActiva: false,
      estadoDescarga: "cancelled",
      espacioLibreBytes: 100 * GB,
    });
    expect(a.tipo).toBe("instalar");
    expect(a.habilitado).toBe(true);
  });
});
