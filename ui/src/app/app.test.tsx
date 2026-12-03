import { render, screen, within, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { RouterProvider } from "react-router";
import { describe, it, expect, vi } from "vitest";
import { crearRouterDePrueba } from "./rutas";

vi.mock("../services/core", () => ({
  ping: () => Promise.resolve({ message: "pong", core_version: "0.1.0" }),
}));

function renderRuta(ruta: string) {
  return render(<RouterProvider router={crearRouterDePrueba(ruta)} />);
}

describe("navegación de la aplicación", () => {
  it.each([
    ["/", "Inicio"],
    ["/catalogo", "Catálogo"],
    ["/buscar", "Buscar"],
    ["/descargas", "Descargas"],
    ["/biblioteca", "Biblioteca"],
    ["/configuracion", "Configuración"],
    ["/notificaciones", "Notificaciones"],
  ])("la ruta %s muestra su título", async (ruta, titulo) => {
    renderRuta(ruta);
    expect(await screen.findByRole("heading", { level: 1, name: titulo })).toBeInTheDocument();
  });

  it("una ruta inexistente muestra un estado explícito", async () => {
    renderRuta("/no-existe");
    expect(await screen.findByRole("heading", { name: "Página no encontrada" })).toBeInTheDocument();
  });

  it("la barra lateral ofrece todas las secciones principales", async () => {
    renderRuta("/");
    const nav = await screen.findByRole("navigation", { name: "Principal" });
    for (const etiqueta of ["Inicio", "Catálogo", "Descargas", "Biblioteca", "Notificaciones", "Configuración"]) {
      expect(within(nav).getByText(etiqueta)).toBeInTheDocument();
    }
  });

  it("el menú lateral se contrae y se expande", async () => {
    const usuario = userEvent.setup();
    renderRuta("/");
    const boton = await screen.findByRole("button", { name: "Contraer menú" });
    await usuario.click(boton);
    expect(screen.getByRole("button", { name: "Expandir menú" })).toHaveAttribute("aria-expanded", "false");
  });

  it("el buscador global lleva a /buscar con el texto", async () => {
    const usuario = userEvent.setup();
    renderRuta("/");
    await usuario.type(await screen.findByPlaceholderText("Buscar por nombre…"), "pixel{Enter}");
    expect(await screen.findByRole("heading", { name: "Buscar" })).toBeInTheDocument();
    expect(within(screen.getByRole("main")).getByDisplayValue("pixel")).toBeInTheDocument();
  });
});

describe("ficha de juego", () => {
  it("un juego sin autorización deshabilita la instalación y muestra el motivo", async () => {
    renderRuta("/juegos/lantern-keep");
    const boton = await screen.findByRole("button", { name: "Instalar" });
    expect(boton).toBeDisabled();
    expect(screen.getByText(/pendiente de renovación/)).toBeInTheDocument();
  });

  it("un juego inexistente muestra un estado de no encontrado", async () => {
    renderRuta("/juegos/no-existe");
    expect(await screen.findByRole("heading", { name: "Juego no encontrado" })).toBeInTheDocument();
  });

  it("un juego retirado muestra el aviso de retirada", async () => {
    renderRuta("/juegos/rail-sim-classic");
    expect(await screen.findByText(/fue retirado del catálogo/)).toBeInTheDocument();
  });
});

describe("tema", () => {
  it("cambiar el tema actualiza el atributo del documento", async () => {
    const usuario = userEvent.setup();
    renderRuta("/configuracion");
    const selector = await screen.findByLabelText("Tema");
    await usuario.selectOptions(selector, "dark");
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("dark"));
    await usuario.selectOptions(selector, "light");
    await waitFor(() => expect(document.documentElement.dataset.theme).toBe("light"));
  });
});
