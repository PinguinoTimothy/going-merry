import type { ReactNode } from "react";

interface Props {
  titulo: string;
  descripcion?: string;
  accion?: ReactNode;
  tipo?: "vacio" | "error";
}

/**
 * Estado vacío o de error explícito. El plan exige que cada lista
 * muestre su estado sin datos, sin conexión o con error.
 */
export function EstadoMensaje({ titulo, descripcion, accion, tipo = "vacio" }: Props) {
  return (
    <section
      className={`estado estado-${tipo}`}
      role={tipo === "error" ? "alert" : "status"}
    >
      <h2>{titulo}</h2>
      {descripcion && <p>{descripcion}</p>}
      {accion}
    </section>
  );
}
