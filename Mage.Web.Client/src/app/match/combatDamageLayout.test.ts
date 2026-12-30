import { describe, expect, it } from 'vitest';
import { buildPlayerLifeSteps, combatTotalsFor, damageScatter } from './combatDamageLayout';

describe('damageScatter', () => {
  it('keeps single hits centered with a slight upward offset', () => {
    expect(damageScatter(0, 1, true)).toEqual({ dx: 0, dy: -6, arcX: 0, tilt: 0 });
    expect(damageScatter(0, 1, false)).toEqual({ dx: 0, dy: -6, arcX: 0, tilt: 0 });
  });

  it('assigns distinct (dx, dy) positions for 2 to 12 hits on both players and creatures', () => {
    for (const isPlayer of [true, false]) {
      for (const count of [2, 3, 4, 5, 6, 8, 12]) {
        const seen = new Set<string>();
        for (let i = 0; i < count; i++) {
          const scatter = damageScatter(i, count, isPlayer);
          const key = `${scatter.dx},${scatter.dy}`;
          expect(seen.has(key), `duplicate slot ${key} for count=${count}, isPlayer=${isPlayer}`).toBe(false);
          seen.add(key);
        }
      }
    }
  });
});

describe('combatTotalsFor', () => {
  it('emits a total only for players hit at least twice', () => {
    const totals = combatTotalsFor([
      { targetId: 'bob', amount: 2, at: 200, isPlayer: true },
      { targetId: 'bob', amount: 3, at: 270, isPlayer: true },
      { targetId: 'bob', amount: 6, at: 340, isPlayer: true },
      { targetId: 'alice', amount: 4, at: 220, isPlayer: true },
      { targetId: 'bear', amount: 2, at: 200, isPlayer: false },
      { targetId: 'bear', amount: 5, at: 260, isPlayer: false },
    ]);
    expect(totals).toEqual([
      { targetId: 'bob', total: 11, at: 480, infect: false },
    ]);
  });

  it('marks infect totals only when every hit is infect', () => {
    expect(combatTotalsFor([
      { targetId: 'bob', amount: 1, at: 100, infect: true, isPlayer: true },
      { targetId: 'bob', amount: 2, at: 200, infect: true, isPlayer: true },
    ])[0]?.infect).toBe(true);

    expect(combatTotalsFor([
      { targetId: 'bob', amount: 1, at: 100, infect: true, isPlayer: true },
      { targetId: 'bob', amount: 2, at: 200, infect: false, isPlayer: true },
    ])[0]?.infect).toBe(false);
  });
});

describe('buildPlayerLifeSteps', () => {
  it('sorts ascending, merges steps within 25ms, and reconciles final delta to nowLife', () => {
    const before = new Map([['bob', 20]]);
    const now = new Map([['bob', 10]]);
    const steps = buildPlayerLifeSteps(
      [
        { targetId: 'bob', delta: -3, at: 350 },
        { targetId: 'bob', delta: -2, at: 200 },
        { targetId: 'bob', delta: -1, at: 220 },
        { targetId: 'bob', delta: -2, at: 500 }, // intentional drift (-8 vs -10 expected)
      ],
      before,
      now,
    );
    expect(steps.get('bob')).toEqual([
      { at: 220, delta: -3 },
      { at: 350, delta: -3 },
      { at: 500, delta: -4 },
    ]);
    const totalDelta = steps.get('bob')!.reduce((sum, s) => sum + s.delta, 0);
    expect(20 + totalDelta).toBe(10);
  });

  it('omits players with fewer than two distinct steps', () => {
    const before = new Map([['bob', 20]]);
    const now = new Map([['bob', 15]]);
    const steps = buildPlayerLifeSteps(
      [
        { targetId: 'bob', delta: -2, at: 200 },
        { targetId: 'bob', delta: -3, at: 215 },
      ],
      before,
      now,
    );
    expect(steps.has('bob')).toBe(false);
  });
});
