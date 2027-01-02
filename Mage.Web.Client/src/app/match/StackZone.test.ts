// @vitest-environment happy-dom
import { describe, expect, test } from 'vitest';
import { stackPriorityStates } from '../../core/game/stackBatch';

describe('stackPriorityStates', () => {
  test('maps protocol priority and standing pass flags without faking per-item state', () => {
    const result = stackPriorityStates([
      { playerId: 'p1', name: 'Alice', hasPriority: true, hasLeft: false, passedTurn: false },
      { playerId: 'p2', name: 'Bob', hasPriority: false, hasLeft: false, passedUntilStackResolved: true },
      { playerId: 'p3', name: 'Carol', hasPriority: false, hasLeft: false, passedTurn: true },
      { playerId: 'p4', name: 'Dave', hasPriority: false, hasLeft: false },
      { playerId: 'p5', name: 'Eve', hasPriority: false, hasLeft: true, passedAllTurns: true },
    ]);
    expect(result).toEqual([
      { id: 'p1', name: 'Alice', state: 'priority' },
      { id: 'p2', name: 'Bob', state: 'passed' },
      { id: 'p3', name: 'Carol', state: 'passed' },
      { id: 'p4', name: 'Dave', state: 'waiting' },
    ]);
  });

  test('returns empty when fewer than two active players remain', () => {
    expect(stackPriorityStates([{ playerId: 'p1', name: 'Solo', hasPriority: true, hasLeft: false }])).toEqual([]);
    expect(stackPriorityStates(undefined)).toEqual([]);
  });
});
