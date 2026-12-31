import { quotaLevel } from "./format";

/** Barra do quanto falta de uma cota. */
export function QuotaBar({ remaining, label }: { remaining: number; label: string }) {
  return (
    <span
      className={`quota-bar is-${quotaLevel(remaining)}`}
      role="progressbar"
      aria-label={label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(remaining)}
    >
      <span style={{ width: `${remaining}%` }} />
    </span>
  );
}
