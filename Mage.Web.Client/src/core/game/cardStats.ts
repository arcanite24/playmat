import type { CardView, PermanentView } from '../../protocol/generated/views';

export type StatTone = 'base' | 'up' | 'down';
export type CostChange = 'reduced' | 'increased' | 'changed';

export interface ComputedStats {
  power: string;
  toughness: string;
  effectiveToughness: string;
  damage: number;
  printedPower?: string;
  printedToughness?: string;
  powerTone: StatTone;
  toughnessTone: StatTone;
  modified: boolean;
  damaged: boolean;
}

export interface EffectiveManaCost {
  symbols: string[];
  baseSymbols: string[];
  change: CostChange;
}

export interface StatOverlay {
  power: string;
  toughness: string;
  powerTone: StatTone;
  toughnessTone: StatTone;
  damaged: boolean;
}

function printedStat(value: string | undefined, original: CardView['originalPower']): string | undefined {
  if (value !== undefined) return value;
  if (original?.cardValue !== undefined) return original.cardValue;
  if (original?.baseValue !== undefined) return String(original.baseValue);
  return undefined;
}

function parseFiniteInt(value: string | undefined): number | null {
  if (value === undefined || value.trim() === '') return null;
  const n = Number(value);
  return Number.isFinite(n) ? n : null;
}

/**
 * Computes Arena-style current stats for a creature card or permanent, subtracting marked damage from toughness
 * and coloring power and toughness independently against printed stats.
 */
export function computedStats(card: PermanentView): ComputedStats | null {
  if (card.power === undefined || card.toughness === undefined) return null;
  const damage = Math.max(0, card.damage ?? 0);
  const printedPower = printedStat(card.original?.power, card.originalPower);
  const printedToughness = printedStat(card.original?.toughness, card.originalToughness);

  const powerNum = parseFiniteInt(card.power);
  const toughnessNum = parseFiniteInt(card.toughness);
  const basePowerNum = parseFiniteInt(printedPower);
  const baseToughnessNum = parseFiniteInt(printedToughness);

  const effectiveToughness = toughnessNum !== null && damage > 0
    ? String(toughnessNum - damage)
    : card.toughness;
  const effectiveToughnessNum = toughnessNum !== null ? toughnessNum - damage : null;

  let powerTone: StatTone = 'base';
  if (powerNum !== null && basePowerNum !== null) {
    if (powerNum > basePowerNum) powerTone = 'up';
    else if (powerNum < basePowerNum) powerTone = 'down';
  }

  let toughnessTone: StatTone = 'base';
  if (damage > 0) {
    toughnessTone = 'down';
  } else if (effectiveToughnessNum !== null && baseToughnessNum !== null) {
    if (effectiveToughnessNum > baseToughnessNum) toughnessTone = 'up';
    else if (effectiveToughnessNum < baseToughnessNum) toughnessTone = 'down';
  }

  const damaged = damage > 0;
  const modified = powerTone !== 'base' || toughnessTone !== 'base' || damaged;

  return {
    power: card.power,
    toughness: card.toughness,
    effectiveToughness,
    damage,
    printedPower,
    printedToughness,
    powerTone,
    toughnessTone,
    modified,
    damaged,
  };
}

/** Converts a computed stats record into the slim overlay prop accepted by CardFace. */
export function toStatOverlay(stats: ComputedStats | null): StatOverlay | undefined {
  if (!stats || !stats.modified) return undefined;
  return {
    power: stats.power,
    toughness: stats.effectiveToughness,
    powerTone: stats.powerTone,
    toughnessTone: stats.toughnessTone,
    damaged: stats.damaged,
  };
}

function normalizeSymbols(cost: string | string[] | undefined): string[] {
  if (!cost) return [];
  const text = Array.isArray(cost) ? cost.join('') : cost;
  return [...text.matchAll(/\{([^}]+)\}/g)].map((match) => `{${match[1].toUpperCase()}}`);
}

function symbolManaValue(symbol: string): number {
  const inner = symbol.replace(/^\{|\}$/g, '').toUpperCase();
  if (inner === 'X') return 0;
  if (/^\d+$/.test(inner)) return Number(inner);
  if (/^2\/[WUBRG]$/.test(inner)) return 2;
  return 1;
}

function manaValueOf(symbols: readonly string[]): number {
  let total = 0;
  for (const symbol of symbols) total += symbolManaValue(symbol);
  return total;
}

function addGenericMana(symbols: readonly string[], extra: number): string[] {
  if (extra <= 0) return [...symbols];
  const out = [...symbols];
  let idx = 0;
  while (idx < out.length && out[idx] === '{X}') idx++;
  if (idx < out.length) {
    const inner = out[idx].replace(/^\{|\}$/g, '');
    if (/^\d+$/.test(inner)) {
      out[idx] = `{${Number(inner) + extra}}`;
      return out;
    }
  }
  out.splice(idx, 0, `{${extra}}`);
  return out;
}

/**
 * Returns the modified mana cost for a card when it differs from its printed cost, using server-emitted
 * `modifiedManaCostStr` when present and falling back to `extraGenericTax` (such as commander tax).
 */
export function effectiveManaCost(
  card: Pick<CardView, 'manaCostLeftStr' | 'modifiedManaCostStr' | 'costChange'> & { manaCost?: string },
  extraGenericTax = 0,
): EffectiveManaCost | null {
  const baseSymbols = normalizeSymbols(card.manaCostLeftStr ?? card.manaCost);
  if (card.modifiedManaCostStr && card.modifiedManaCostStr.length > 0) {
    const symbols = normalizeSymbols(card.modifiedManaCostStr);
    if (symbols.length === 0 || symbols.join('') === baseSymbols.join('')) return null;
    let change: CostChange = card.costChange ?? 'changed';
    if (!card.costChange && baseSymbols.length > 0) {
      const baseMv = manaValueOf(baseSymbols);
      const effMv = manaValueOf(symbols);
      change = effMv < baseMv ? 'reduced' : effMv > baseMv ? 'increased' : 'changed';
    }
    return { symbols, baseSymbols, change };
  }
  if (extraGenericTax > 0 && baseSymbols.length > 0) {
    const symbols = addGenericMana(baseSymbols, extraGenericTax);
    if (symbols.join('') === baseSymbols.join('')) return null;
    return { symbols, baseSymbols, change: 'increased' };
  }
  return null;
}
