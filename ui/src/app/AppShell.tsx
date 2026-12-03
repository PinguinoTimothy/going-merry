import { useEffect } from "react";
import { Outlet } from "react-router";
import { useAjustes } from "../store/settings";
import { useDescargas } from "../store/downloads";
import { useNotificaciones } from "../store/notifications";
import { Sidebar } from "./Sidebar";
import { TopBar } from "./TopBar";

/** Layout general: navegación lateral, barra superior y contenido de la ruta. */
export function AppShell() {
  const cargarAjustes = useAjustes((s) => s.cargar);
  const cargarDescargas = useDescargas((s) => s.cargar);
  const escucharDescargas = useDescargas((s) => s.escuchar);
  const cargarNotificaciones = useNotificaciones((s) => s.cargar);

  useEffect(() => {
    void cargarAjustes();
    void cargarDescargas();
    void escucharDescargas();
    void cargarNotificaciones();
  }, [cargarAjustes, cargarDescargas, escucharDescargas, cargarNotificaciones]);

  return (
    <div className="aplicacion">
      <Sidebar />
      <div className="contenido-principal">
        <TopBar />
        <main id="contenido">
          <Outlet />
        </main>
      </div>
    </div>
  );
}
