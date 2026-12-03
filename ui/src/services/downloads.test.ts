import { describe, it, expect } from "vitest";
import { aDescarga, type DescargaVista } from "./downloads";

const vista: DescargaVista = {
  id: 7,
  slug: "ember-chess",
  title: "Ember Chess",
  state: "paused",
  bytesDone: 500,
  bytesTotal: 1000,
  bytesPerSecond: 0,
  installDir: "/datos/descargas",
  errorMessage: null,
};

describe("aDescarga", () => {
  it("convierte el identificador numérico en texto, como usa la interfaz", () => {
    expect(aDescarga(vista).id).toBe("7");
  });

  it("conserva el estado y los bytes que envía el núcleo", () => {
    const item = aDescarga({ ...vista, state: "downloaded", bytesDone: 1000 });
    expect(item.state).toBe("downloaded");
    expect(item.bytesDone).toBe(1000);
  });

  it("solo añade el motivo de error cuando existe", () => {
    expect(aDescarga(vista)).not.toHaveProperty("errorMessage");
    const conMotivo = aDescarga({ ...vista, errorMessage: "fuente revocada" });
    expect(conMotivo.errorMessage).toBe("fuente revocada");
  });
});
