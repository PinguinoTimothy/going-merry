import { createHashRouter, createMemoryRouter, type RouteObject } from "react-router";
import { AppShell } from "./AppShell";
import { HomePage } from "../features/home/HomePage";
import { SearchPage } from "../features/search/SearchPage";
import { CatalogPage } from "../features/catalog/CatalogPage";
import { GamePage } from "../features/game-page/GamePage";
import { DownloadsPage } from "../features/downloads/DownloadsPage";
import { LibraryPage } from "../features/library/LibraryPage";
import { SettingsPage } from "../features/settings/SettingsPage";
import { NotificationsPage } from "../features/notifications/NotificationsPage";
import { EstadoMensaje } from "../components/EstadoMensaje";

/**
 * Definición única de rutas. Se usa un router de hash porque la ventana
 * sirve la aplicación desde un origen local y no hay servidor que
 * resuelva rutas profundas al recargar.
 */
export const definicionRutas: RouteObject[] = [
  {
    path: "/",
    element: <AppShell />,
    children: [
      { index: true, element: <HomePage /> },
      { path: "buscar", element: <SearchPage /> },
      { path: "catalogo", element: <CatalogPage /> },
      { path: "juegos/:slug", element: <GamePage /> },
      { path: "descargas", element: <DownloadsPage /> },
      { path: "biblioteca", element: <LibraryPage /> },
      { path: "configuracion", element: <SettingsPage /> },
      { path: "notificaciones", element: <NotificationsPage /> },
      {
        path: "*",
        element: (
          <EstadoMensaje
            titulo="Página no encontrada"
            descripcion="La sección que buscas no existe."
          />
        ),
      },
    ],
  },
];

export function crearRouter() {
  return createHashRouter(definicionRutas);
}

/** Router en memoria para pruebas, con la ruta inicial indicada. */
export function crearRouterDePrueba(rutaInicial: string) {
  return createMemoryRouter(definicionRutas, { initialEntries: [rutaInicial] });
}
