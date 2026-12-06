// Small formatting helpers shared by the result views.

/** Format a number for the current interface language. */
export function formatNumber(value: number, maximumFractionDigits = 1): string {
  if (!Number.isFinite(value)) return "—";
  try {
    return new Intl.NumberFormat(document.documentElement.lang || undefined, {
      maximumFractionDigits,
    }).format(value);
  } catch {
    return String(value);
  }
}

/** Elapsed milliseconds are reported with up to two significant decimals. */
export function formatElapsed(milliseconds: number): string {
  if (!Number.isFinite(milliseconds) || milliseconds < 0) return "—";
  return formatNumber(milliseconds, 2);
}

export function joinNames(names: readonly string[], separator = ", "): string {
  return names.join(separator);
}
