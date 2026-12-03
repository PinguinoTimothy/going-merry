import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { RouterProvider } from "react-router";
import { describe, it, expect, vi } from "vitest";
import { crearRouterDePrueba } from "../../app/rutas";

vi.mock("../../services/core", () => ({
  ping: () => Promise.resolve({ message: "pong", core_version: "0.1.0" }),
}));

describe("gestor de descargas", () => {
  it("pausar una descarga en curso la pasa a estado pausada", async () => {
    const usuario = userEvent.setup();
    render(<RouterProvider router={crearRouterDePrueba("/descargas")} />);

    const fila = (await screen.findByText("Ember Chess")).closest("li")!;
    await usuario.click(within(fila).getByRole("button", { name: "Pausar" }));

    expect(await within(fila).findByText("Pausada")).toBeInTheDocument();
    expect(within(fila).getByRole("button", { name: "Reanudar" })).toBeInTheDocument();
  });

  it("una descarga terminada indica que la verificación llega en la fase 6", async () => {
    const { useDescargas } = await import("../../store/downloads");
    const { descargas } = await import("../../services/mocks/data");
    descargas.push({
      id: "dl-test-downloaded",
      slug: "ember-chess",
      title: "Ember Chess Descargado",
      state: "downloaded",
      bytesDone: 10,
      bytesTotal: 10,
      bytesPerSecond: 0,
      installDir: "/tmp",
    });
    await useDescargas.getState().cargar();
    render(<RouterProvider router={crearRouterDePrueba("/descargas")} />);

    const fila = (await screen.findByText("Ember Chess Descargado")).closest("li")!;
    expect(within(fila).getByText("Descargada")).toBeInTheDocument();
    expect(within(fila).getByText(/fase 6/)).toBeInTheDocument();
  });

  it("muestra la sección de errores con el fallo de verificación", async () => {
    render(<RouterProvider router={crearRouterDePrueba("/descargas")} />);
    const errores = await screen.findByRole("region", { name: "Errores" });
    expect(within(errores).getByText(/no coincide con el publicado/)).toBeInTheDocument();
  });
});
