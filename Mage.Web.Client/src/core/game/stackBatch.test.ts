import { describe, expect, it } from 'vitest';
import type { CardView } from '../../protocol/generated/views';
import {
  FAST_RESOLVE_THRESHOLD,
  groupStackItems,
  permanentLooks,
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

  it('counts triggers about permanents that look the same as copies, but not chosen targets', () => {
    const elemental = { name: 'Elemental', isToken: true, power: '1', toughness: '1' };
    const battlefield = { e1: elemental, e2: elemental, e3: elemental, big: { ...elemental, power: '2' } };
    const selvala = (id: string, about: string): CardView => ({
      ...purphorosTrigger(id, 'p1', [about]),
      rules: [
        "Whenever another creature enters, its controller may draw a card if its power is greater than each other creature's power.",
        `<i>Related objects: [<font color='red'>Elemental [P0.${about}]</font>]</i>`,
      ],
    });
    const stack = { s1: selvala('s1', 'e1'), s2: selvala('s2', 'e2'), s3: selvala('s3', 'e3'), s4: selvala('s4', 'big'), s5: selvala('s5', 'gone') };
    const view = { players: [{ playerId: 'p1', battlefield }], stack };
    expect(topSameEffectRun(view, true)?.ids).toEqual(['s1', 's2', 's3']);
    expect(groupStackItems(Object.values(stack), new Set(), new Set(), permanentLooks(view)).map((group) => group.count)).toEqual([3, 1, 1]);
    // three bolts at three tokens were aimed, each at its own
    const bolts = { b1: boltSpell('b1', 'p1', ['e1']), b2: boltSpell('b2', 'p1', ['e2']) };
    expect(topSameEffectRun({ ...view, stack: bolts }, true)?.count).toBe(1);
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
