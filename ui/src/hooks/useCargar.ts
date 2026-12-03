import { useCallback, useEffect, useState } from "react";

export interface Carga<T> {
  datos: T | undefined;
  cargando: boolean;
  error: string | undefined;
  recargar: () => void;
}

/**
 * Carga datos desde un servicio con estados de carga y error explícitos.
 * Cuando el servicio sea el núcleo real, la forma de este hook no cambia.
 */
export function useCargar<T>(fn: () => Promise<T>, claves: unknown[] = []): Carga<T> {
  const [datos, setDatos] = useState<T | undefined>(undefined);
  const [cargando, setCargando] = useState(true);
  const [error, setError] = useState<string | undefined>(undefined);
  const [version, setVersion] = useState(0);

  const recargar = useCallback(() => setVersion((v) => v + 1), []);

  useEffect(() => {
    let cancelado = false;
    setCargando(true);
    setError(undefined);
    fn()
      .then((resultado) => {
        if (!cancelado) setDatos(resultado);
      })
      .catch((err: unknown) => {
        if (!cancelado) setError(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        if (!cancelado) setCargando(false);
      });
    return () => {
      cancelado = true;
    };
    // Las claves se pasan explícitamente; `fn` suele ser una función nueva en cada render.
  }, [version, ...claves]);

  return { datos, cargando, error, recargar };
}
