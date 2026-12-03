/** Días de antigüedad del catálogo a partir de la fecha de firma del índice. */
export const DIAS_CATALOGO_OBSOLETO = 7;

const MS_POR_DIA = 24 * 60 * 60 * 1000;

export function diasDesde(iso: string, ahora: Date = new Date()): number {
  const fecha = new Date(iso).getTime();
  if (Number.isNaN(fecha)) return 0;
  return Math.max(0, Math.floor((ahora.getTime() - fecha) / MS_POR_DIA));
}
