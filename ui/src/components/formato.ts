const UNIDADES = ["B", "KB", "MB", "GB", "TB"] as const;

/** Formatea bytes en unidades decimales, con coma decimal en español. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  let valor = bytes;
  let indice = 0;
  while (valor >= 1000 && indice < UNIDADES.length - 1) {
    valor /= 1000;
    indice++;
  }
  const decimales = indice === 0 || valor >= 100 ? 0 : 1;
  return `${valor.toLocaleString("es-ES", {
    minimumFractionDigits: decimales,
    maximumFractionDigits: decimales,
  })} ${UNIDADES[indice]}`;
}

/** Fecha corta en español. Acepta cadenas ISO con desfase horario. */
export function formatFecha(iso: string): string {
  const fecha = new Date(iso);
  if (Number.isNaN(fecha.getTime())) return "—";
  return fecha.toLocaleDateString("es-ES", {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
}

/** Fecha y hora cortas en español. */
export function formatFechaHora(iso: string): string {
  const fecha = new Date(iso);
  if (Number.isNaN(fecha.getTime())) return "—";
  return fecha.toLocaleString("es-ES", {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export const ETIQUETA_PLATAFORMA: Record<"windows" | "linux" | "macos", string> = {
  windows: "Windows",
  linux: "Linux",
  macos: "macOS",
};
