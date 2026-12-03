import { useState } from "react";
import { Link } from "react-router";
import { EstadoMensaje } from "../../components/EstadoMensaje";
import { formatFechaHora } from "../../components/formato";
import type { NotificationLevel } from "../../domain/types";
import { noLeidas, useNotificaciones } from "../../store/notifications";

/** Notificaciones: lista cronológica, filtrable por nivel, con acciones de lectura y borrado. */
export function NotificationsPage() {
  const items = useNotificaciones((s) => s.items);
  const marcarLeida = useNotificaciones((s) => s.marcarLeida);
  const marcarTodas = useNotificaciones((s) => s.marcarTodas);
  const eliminar = useNotificaciones((s) => s.eliminar);
  const vaciar = useNotificaciones((s) => s.vaciar);
  const [nivel, setNivel] = useState<NotificationLevel | "todas">("todas");

  const ordenadas = [...items].sort((a, b) => b.createdAt.localeCompare(a.createdAt));
  const visibles = ordenadas.filter((n) => nivel === "todas" || n.level === nivel);

  return (
    <div className="pagina">
      <h1>Notificaciones</h1>
      <p className="texto-secundario" aria-live="polite">{noLeidas(items)} sin leer</p>

      <div className="fila-controles">
        <label>
          Nivel
          <select value={nivel} onChange={(e) => setNivel(e.target.value as typeof nivel)}>
            <option value="todas">Todas</option>
            <option value="info">Información</option>
            <option value="warning">Avisos</option>
            <option value="error">Errores</option>
          </select>
        </label>
        <div className="fila-acciones">
          <button type="button" onClick={() => void marcarTodas()} disabled={noLeidas(items) === 0}>
            Marcar todas como leídas
          </button>
          <button type="button" className="boton-secundario" onClick={() => void vaciar()} disabled={items.length === 0}>
            Borrar todas
          </button>
        </div>
      </div>

      {visibles.length === 0 ? (
        <EstadoMensaje titulo="No hay notificaciones" descripcion="Aquí aparecerán descargas, verificaciones y avisos del catálogo." />
      ) : (
        <ul className="lista-notificaciones">
          {visibles.map((n) => (
            <li key={n.id} className={n.read ? "leida" : "no-leida"}>
              <div>
                <span className={`insignia nivel-${n.level}`}>{n.level}</span>{" "}
                <strong>{n.title}</strong>
                <span className="texto-secundario"> · {formatFechaHora(n.createdAt)}</span>
              </div>
              <p>{n.body}</p>
              <div className="fila-acciones">
                {n.gameSlug && <Link to={`/juegos/${n.gameSlug}`}>Ver juego</Link>}
                {!n.read && (
                  <button type="button" className="boton-secundario" onClick={() => void marcarLeida(n.id)}>
                    Marcar como leída
                  </button>
                )}
                <button type="button" className="boton-secundario" onClick={() => void eliminar(n.id)}>
                  Borrar
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
