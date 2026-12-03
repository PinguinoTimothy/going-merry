import type { License } from "../domain/types";

/** Insignia de licencia. Siempre visible en tarjetas y fichas. */
export function LicenciaBadge({ licencia }: { licencia: License }) {
  return (
    <span className={`insignia insignia-licencia licencia-${licencia.code}`}>
      {licencia.name}
    </span>
  );
}
