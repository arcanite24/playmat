import { describe, expect, it } from 'vitest';
import type { CardView } from '../../protocol/generated/views';
import {
  FAST_RESOLVE_THRESHOLD,
  groupStackItems,
  remainingSameEffectCount,
  stackEffectKey,
  stackStrictEffectKey,
  topSameEffectRun,
} from './stackBatch';

function purphorosTrigger(id: string, controllerId = 'p1', targets: string[] = []): CardView {
  return {
    id,
    name: 'Ability',
    mageObjectType: 'ABILITY_STACK_FROM_CARD',
    isAbility: true,
    controllerId,
    targets,
    rules: ['Whenever another creature you control enters, Purphoros deals 2 damage to each opponent.'],
    sourceCard: { name: 'Purphoros, God of the Forge' },
  } as CardView & { sourceCard: CardView };
}

function boltSpell(id: string, controllerId = 'p1', targets: string[] = ['p2']): CardView {
  return {
    id,
    name: 'Lightning Bolt',
    controllerId,
    targets,
    rules: ['Lightning Bolt deals 3 damage to any target.'],
  };
}

describe('stackBatch', () => {
  it('ignores object id and targets in stackEffectKey, includes targets in stackStrictEffectKey', () => {
    const a = boltSpell('s1', 'p1', ['p2']);
    const b = boltSpell('s2', 'p1', ['c1']);
    expect(stackEffectKey(a)).toBe(stackEffectKey(b));
    expect(stackStrictEffectKey(a)).not.toBe(stackStrictEffectKey(b));

    const opp = boltSpell('s3', 'p2', ['p1']);
    expect(stackEffectKey(a)).not.toBe(stackEffectKey(opp));
  });

  it('finds contiguous top-of-stack runs and respects strict vs non-strict matching', () => {
    const view = {
      stack: {
        t1: purphorosTrigger('t1'),
        t2: purphorosTrigger('t2'),
        t3: purphorosTrigger('t3', 'p1', ['p2']),
        b1: boltSpell('b1'),
        t4: purphorosTrigger('t4'),
      },
    };
    const strictRun = topSameEffectRun(view, true);
    expect(strictRun?.count).toBe(2);
    expect(strictRun?.ids).toEqual(['t1', 't2']);
    expect(FAST_RESOLVE_THRESHOLD).toBe(2);

    const looseRun = topSameEffectRun(view, false);
    expect(looseRun?.count).toBe(3);
    expect(looseRun?.ids).toEqual(['t1', 't2', 't3']);
  });

  it('counts remaining copies sharing the same effect key', () => {
    const departed = [purphorosTrigger('t1')];
    const nextStack = [purphorosTrigger('t2'), boltSpell('b1'), purphorosTrigger('t3')];
    expect(remainingSameEffectCount(departed, nextStack)).toBe(2);
    expect(remainingSameEffectCount(departed, [boltSpell('b1')])).toBe(0);
  });

  it('groups contiguous identical stack items while leaving clickable or selected items ungrouped', () => {
    const items = [
      purphorosTrigger('t1'),
      purphorosTrigger('t2'),
      purphorosTrigger('t3'),
      boltSpell('b1'),
      purphorosTrigger('t4'),
      purphorosTrigger('t5'),
    ];
    const grouped = groupStackItems(items, new Set(), new Set());
    expect(grouped.map((g) => [g.lead.id, g.count])).toEqual([
      ['t1', 3],
      ['b1', 1],
      ['t4', 2],
    ]);

    const withClickable = groupStackItems(items, new Set(['t2']), new Set(['t4']));
    expect(withClickable.map((g) => [g.lead.id, g.count])).toEqual([
      ['t1', 1],
      ['t2', 1],
      ['t3', 1],
      ['b1', 1],
      ['t4', 1],
      ['t5', 1],
    ]);
  });
});
