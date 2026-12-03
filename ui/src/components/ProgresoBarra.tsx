interface Props {
  valor: number;
  total: number;
  etiqueta: string;
}

/** Barra de progreso accesible. Mide bytes, no tiempo. */
export function ProgresoBarra({ valor, total, etiqueta }: Props) {
  const porcentaje = total > 0 ? Math.min(100, Math.round((valor / total) * 100)) : 0;
  return (
    <div
      className="progreso"
      role="progressbar"
      aria-label={etiqueta}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={porcentaje}
    >
      <div className="progreso-relleno" style={{ width: `${porcentaje}%` }} />
    </div>
  );
}
