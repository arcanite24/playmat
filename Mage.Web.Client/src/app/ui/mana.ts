const SINGLE_MANA_SYMBOLS = new Set([
  'W', 'U', 'B', 'R', 'G', 'C', 'S', 'X', 'Y', 'Z', 'T', 'Q', 'E', 'P', 'A', 'H', 'D',
  'CHAOS', 'PW', 'TK', '∞',
]);

/** True only for real Magic mana/card symbols that exist in mana-font (not placeholders like `{this}`). */
export function isManaSymbol(symbol: string): boolean {
  const upper = symbol.trim().toUpperCase();
  if (!upper) return false;
  if (SINGLE_MANA_SYMBOLS.has(upper)) return true;
  if (/^\d+$/.test(upper)) return true;
  if (/^[WUBRGCSX2](?:\/[WUBRGCP])+$/.test(upper)) return true;
  if (/^H[WUBRG]$/.test(upper)) return true;
  return false;
}

/** Mana symbol helpers for XMage cost strings. */
export function parseSymbols(cost: string | string[] | undefined): string[] {
  if (!cost) return [];
  const text = Array.isArray(cost) ? cost.join('') : cost;
  return [...text.matchAll(/\{([^}]+)\}/g)].map((match) => match[1].toUpperCase());
}

/** Mana font class suffix for one symbol, e.g. "W/U" -> "wu", "2/W" -> "2w", "T" -> "tap". */
export function manaClass(symbol: string): string {
  const normalized = symbol.replace(/\//g, '').toLowerCase();
  if (normalized === 't') return 'tap';
  if (normalized === 'q') return 'untap';
  if (normalized === '∞') return 'infinity';
  return normalized;
}
