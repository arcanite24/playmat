import type { CardView } from '../../protocol/generated/views';

const COLOR_ORDER = ['white', 'blue', 'black', 'red', 'green'] as const;

/** White, blue, black, red, green, then multicolor, then colorless. */
function colorRank(card: CardView): number {
  const colors = COLOR_ORDER.filter((color) => card.color?.[color]);
  if (colors.length === 0) return COLOR_ORDER.length + 1;
  return colors.length > 1 ? COLOR_ORDER.length : COLOR_ORDER.indexOf(colors[0]);
}

/** The hand as Arena lays it out: lands first, then by mana value, then by color, then by name. */
export function sortHand<T extends CardView>(cards: readonly T[]): T[] {
  const isLand = (card: CardView) => (card.cardTypes ?? []).includes('LAND');
  return [...cards].sort((a, b) =>
    Number(isLand(b)) - Number(isLand(a))
    || (a.manaValue ?? 0) - (b.manaValue ?? 0)
    || colorRank(a) - colorRank(b)
    || (a.name ?? '').localeCompare(b.name ?? ''));
}

/**
 * Applies a player's custom card order (by card id) to their current hand. Cards already ordered keep their relative
 * positions; newly drawn cards join at the end in their existing order.
 */
export function applyHandOrder<T extends CardView>(cards: readonly T[], order: readonly string[]): T[] {
  if (order.length === 0 || cards.length <= 1) return [...cards];
  const rank = new Map<string, number>();
  order.forEach((id, index) => {
    if (!rank.has(id)) rank.set(id, index);
  });
  return [...cards].sort((a, b) => {
    const ra = a.id ? rank.get(a.id) : undefined;
    const rb = b.id ? rank.get(b.id) : undefined;
    if (ra !== undefined && rb !== undefined) return ra - rb;
    if (ra !== undefined) return -1;
    if (rb !== undefined) return 1;
    return 0;
  });
}

/** Moves the id at `fromIndex` to `toIndex`, returning a new ordered list of ids. */
export function reorderHandIds(ids: readonly string[], fromIndex: number, toIndex: number): string[] {
  const length = ids.length;
  if (length <= 1) return [...ids];
  const from = Math.max(0, Math.min(length - 1, fromIndex));
  const to = Math.max(0, Math.min(length - 1, toIndex));
  if (from === to) return [...ids];
  const next = [...ids];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  return next;
}
