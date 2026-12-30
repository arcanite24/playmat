/**
 * Pure layout and timing helpers for combat damage callouts and multi-hit life updates.
 * Kept free of DOM/React so every scatter offset, total badge, and life step is deterministic and testable.
 */

export interface HitScatter {
  dx: number;
  dy: number;
  arcX: number;
  tilt: number;
}

export interface CombatTotal {
  targetId: string;
  total: number;
  at: number;
  infect: boolean;
}

export interface LifeStep {
  at: number;
  delta: number;
}

// Alternating fan patterns so consecutive hits on the same target spread cleanly left/right/up/down.
const PLAYER_FAN: readonly HitScatter[] = [
  { dx: 0, dy: -28, arcX: 0, tilt: 0 },
  { dx: -52, dy: 4, arcX: -18, tilt: -5 },
  { dx: 52, dy: -4, arcX: 18, tilt: 5 },
  { dx: -96, dy: -26, arcX: -28, tilt: -7 },
  { dx: 96, dy: -22, arcX: 28, tilt: 7 },
  { dx: -44, dy: 30, arcX: -14, tilt: -3 },
  { dx: 44, dy: 28, arcX: 14, tilt: 3 },
  { dx: 0, dy: -58, arcX: 0, tilt: 1 },
];

const CREATURE_FAN: readonly HitScatter[] = [
  { dx: 0, dy: -24, arcX: 0, tilt: 0 },
  { dx: -32, dy: 8, arcX: -12, tilt: -4.5 },
  { dx: 32, dy: 2, arcX: 12, tilt: 4.5 },
  { dx: -58, dy: -20, arcX: -20, tilt: -6 },
  { dx: 58, dy: -16, arcX: 20, tilt: 6 },
  { dx: -26, dy: 26, arcX: -10, tilt: -3 },
  { dx: 26, dy: 24, arcX: 10, tilt: 3 },
  { dx: 0, dy: -48, arcX: 0, tilt: 1 },
];

/**
 * Deterministic per-target scatter offset for a damage number so multiple hits on the same player or creature
 * never stack on the exact same pixel.
 */
export function damageScatter(slotIndex: number, totalOnTarget: number, isPlayer: boolean): HitScatter {
  if (totalOnTarget <= 1) return { dx: 0, dy: -6, arcX: 0, tilt: 0 };
  const pattern = isPlayer ? PLAYER_FAN : CREATURE_FAN;
  const safeSlot = Math.max(0, Math.floor(slotIndex));
  const base = pattern[safeSlot % pattern.length];
  const tier = Math.floor(safeSlot / pattern.length);
  if (tier === 0) return base;
  const stepY = isPlayer ? -34 : -26;
  const nudgeX = (tier % 2 === 1 ? 1 : -1) * (isPlayer ? 18 : 12);
  return {
    dx: base.dx + nudgeX,
    dy: base.dy + tier * stepY,
    arcX: base.arcX + (tier % 2 === 1 ? 6 : -6),
    tilt: base.tilt * -0.8,
  };
}

/**
 * Summarizes multi-hit combat damage against each player into a single cumulative callout that pops right after
 * the final strike lands.
 */
export function combatTotalsFor(
  hits: readonly { targetId: string; amount: number; at: number; infect?: boolean; isPlayer: boolean }[],
): CombatTotal[] {
  const grouped = new Map<string, { total: number; count: number; maxAt: number; allInfect: boolean }>();
  for (const hit of hits) {
    if (!hit.isPlayer || hit.amount <= 0) continue;
    const entry = grouped.get(hit.targetId) ?? { total: 0, count: 0, maxAt: 0, allInfect: true };
    entry.total += hit.amount;
    entry.count += 1;
    entry.maxAt = Math.max(entry.maxAt, hit.at);
    entry.allInfect = entry.allInfect && !!hit.infect;
    grouped.set(hit.targetId, entry);
  }
  const totals: CombatTotal[] = [];
  for (const [targetId, entry] of grouped) {
    if (entry.count < 2) continue;
    totals.push({
      targetId,
      total: entry.total,
      at: entry.maxAt + 140,
      infect: entry.allInfect,
    });
  }
  return totals;
}

const MERGE_WINDOW_MS = 25;

/**
 * Builds step-by-step timed life deltas for players taking multiple hits or heals in one update.
 * Steps within 25ms are coalesced, and the final step is reconciled against `beforeLife`/`nowLife` so the
 * displayed total always matches the server's authoritative life at the end.
 */
export function buildPlayerLifeSteps(
  hits: readonly { targetId: string; delta: number; at: number }[],
  beforeLife: ReadonlyMap<string, number>,
  nowLife: ReadonlyMap<string, number>,
): Map<string, readonly LifeStep[]> {
  const grouped = new Map<string, LifeStep[]>();
  for (const hit of hits) {
    if (!nowLife.has(hit.targetId) || !beforeLife.has(hit.targetId) || hit.delta === 0) continue;
    const list = grouped.get(hit.targetId) ?? [];
    list.push({ at: Math.max(0, hit.at), delta: hit.delta });
    grouped.set(hit.targetId, list);
  }
  const result = new Map<string, readonly LifeStep[]>();
  for (const [targetId, raw] of grouped) {
    raw.sort((a, b) => a.at - b.at);
    const merged: LifeStep[] = [];
    for (const step of raw) {
      const prev = merged[merged.length - 1];
      if (prev && step.at - prev.at <= MERGE_WINDOW_MS) {
        prev.delta += step.delta;
        prev.at = Math.max(prev.at, step.at);
      } else {
        merged.push({ at: step.at, delta: step.delta });
      }
    }
    const nonZero = merged.filter((step) => step.delta !== 0);
    if (nonZero.length < 2) continue;
    const expectedDelta = (nowLife.get(targetId) ?? 0) - (beforeLife.get(targetId) ?? 0);
    const sumBeforeLast = nonZero.slice(0, -1).reduce((acc, step) => acc + step.delta, 0);
    nonZero[nonZero.length - 1] = {
      at: nonZero[nonZero.length - 1].at,
      delta: expectedDelta - sumBeforeLast,
    };
    result.set(targetId, nonZero);
  }
  return result;
}
