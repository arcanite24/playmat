// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { GameView, PlayerView } from '../../protocol/generated/views';
import { changeIn, createTablePlayback, isAiActionBeat, isUnreactableStackBeat, lifeStepsIn, noteBeats, tablePlayback, UNREACTABLE_HOLD_MS } from './beats';

beforeEach(() => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout', 'performance'] });
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe('tablePlayback', () => {
  it('is ready once the noted playback is over, counted from when it was noted', () => {
    const view: GameView = { turn: 1 };
    noteBeats(view, { impact: 300, land: 0, settle: 800 });
    vi.advanceTimersByTime(200);
    const ready = vi.fn();
    tablePlayback.present(view, ready);
    vi.advanceTimersByTime(599);
    expect(ready).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ready).toHaveBeenCalledTimes(1);
  });

  it('waits for the view to be noted, then for its playback', () => {
    const view: GameView = { turn: 2 };
    const ready = vi.fn();
    tablePlayback.present(view, ready);
    vi.advanceTimersByTime(50);
    noteBeats(view, { impact: 0, land: 0, settle: 500 });
    vi.advanceTimersByTime(499);
    expect(ready).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ready).toHaveBeenCalledTimes(1);
  });

  it("doesn't wait long for a view that is never noted", () => {
    const ready = vi.fn();
    tablePlayback.present({ turn: 3 }, ready);
    vi.advanceTimersByTime(250);
    expect(ready).toHaveBeenCalledTimes(1);
  });

  it('a hidden page never waits', () => {
    vi.spyOn(document, 'hidden', 'get').mockReturnValue(true);
    const view: GameView = { turn: 4 };
    noteBeats(view, { impact: 0, land: 0, settle: 900 });
    const ready = vi.fn();
    tablePlayback.present(view, ready);
    expect(ready).toHaveBeenCalledTimes(1);
  });

  it('a cancelled hold never calls back', () => {
    const view: GameView = { turn: 5 };
    noteBeats(view, { impact: 0, land: 0, settle: 400 });
    const ready = vi.fn();
    tablePlayback.present(view, ready)();
    vi.advanceTimersByTime(1000);
    expect(ready).not.toHaveBeenCalled();
  });
});

describe('changeIn', () => {
  it("counts down to each object's noted change", () => {
    noteBeats({ turn: 6 }, { impact: 300, land: 0, settle: 300, changes: new Map([['bob', 300]]) });
    expect(changeIn('bob')).toBe(300);
    vi.advanceTimersByTime(100);
    expect(changeIn('bob')).toBe(200);
    expect(changeIn('alice')).toBe(0);
    expect(changeIn(null)).toBe(0);
  });

  it('tracks remaining lifeStepsIn and clears expired entries', () => {
    noteBeats(
      { turn: 7 },
      {
        impact: 200,
        land: 0,
        settle: 600,
        lifeSteps: new Map([['bob', [{ at: 200, delta: -2 }, { at: 420, delta: -5 }]]]),
      },
    );
    expect(lifeStepsIn('bob')).toEqual([
      { at: 200, delta: -2 },
      { at: 420, delta: -5 },
    ]);
    vi.advanceTimersByTime(250);
    expect(lifeStepsIn('bob')).toEqual([
      { at: 0, delta: -2 },
      { at: 170, delta: -5 },
    ]);
    vi.advanceTimersByTime(200);
    noteBeats({ turn: 8 }, { impact: 0, land: 0, settle: 0 });
    expect(lifeStepsIn('bob')).toEqual([]);
  });
});

describe('AI action pacing', () => {
  const players = [
    { playerId: 'me', name: 'You', isHuman: true },
    { playerId: 'ai1', name: 'AI 1', isHuman: false },
  ];

  it('detects AI stack casts, resolutions and combat declarations while ignoring human actions and empty steps', () => {
    const base: GameView = { turn: 3, players, stack: {} };
    const aiCast: GameView = { turn: 3, players, stack: { s1: { id: 's1', name: 'Murder', controllerId: 'ai1' } } };
    const humanCast: GameView = { turn: 3, players, stack: { s2: { id: 's2', name: 'Opt', controllerId: 'me' } } };
    const aiAttack: GameView = { turn: 3, players, combat: [{ attackers: { c1: { id: 'c1', controllerId: 'ai1' } } }] };

    expect(isAiActionBeat(base, aiCast)).toBe(true);
    expect(isAiActionBeat(aiCast, aiCast)).toBe(false);
    expect(isAiActionBeat(aiCast, base)).toBe(true);
    expect(isAiActionBeat(base, humanCast)).toBe(false);
    expect(isAiActionBeat(base, aiAttack)).toBe(true);
    expect(isAiActionBeat(base, { ...base, step: 'END_TURN' })).toBe(false);
  });

  it('holds AI spell views for the configured delay even when VFX settle is 0 or never noted', () => {
    const stage = createTablePlayback({ aiDelayMs: 2500 });
    expect(stage.maxHoldMs).toBeGreaterThanOrEqual(4500);
    expect(stage.backlog).toBeGreaterThan(5);

    const base: GameView = { turn: 3, players, stack: {} };
    const aiCast: GameView = { turn: 3, players, stack: { s1: { id: 's1', name: 'Murder', controllerId: 'ai1' } } };

    // initial view does not wait on AI delay
    noteBeats(base, { impact: 0, land: 0, settle: 0 });
    const firstReady = vi.fn();
    stage.present(base, firstReady);
    expect(firstReady).toHaveBeenCalledTimes(1);

    // AI casts an instant: held for the full 2500ms even with 0 VFX settle
    noteBeats(aiCast, { impact: 0, land: 0, settle: 0 });
    const castReady = vi.fn();
    stage.present(aiCast, castReady);
    vi.advanceTimersByTime(2499);
    expect(castReady).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(castReady).toHaveBeenCalledTimes(1);
  });

  it('waits the full AI delay even when Vfx never notes the view', () => {
    const stage = createTablePlayback({ aiDelayMs: 1500 });
    const base: GameView = { turn: 4, players, stack: {} };
    const aiCast: GameView = { turn: 4, players, stack: { s1: { id: 's1', name: 'Go for the Throat', controllerId: 'ai1' } } };

    noteBeats(base, { impact: 0, land: 0, settle: 0 });
    stage.present(base, vi.fn());

    const ready = vi.fn();
    stage.present(aiCast, ready);
    vi.advanceTimersByTime(1499);
    expect(ready).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ready).toHaveBeenCalledTimes(1);
  });

  it('caps AI delay for repeated identical stack resolutions when fastResolveStack is on', () => {
    const stage = createTablePlayback({ aiDelayMs: 2000, fastResolveStack: true });
    const trig = (id: string) => ({
      id,
      name: 'Ability',
      mageObjectType: 'ABILITY_STACK_FROM_CARD' as const,
      isAbility: true,
      controllerId: 'ai1',
      rules: ['Deal 2 damage to each opponent.'],
      sourceCard: { name: 'Purphoros, God of the Forge' },
    });
    const before: GameView = { turn: 5, players, stack: { t1: trig('t1'), t2: trig('t2'), t3: trig('t3') } };
    const afterOne: GameView = { turn: 5, players, stack: { t2: trig('t2'), t3: trig('t3') } };
    const empty: GameView = { turn: 5, players, stack: {} };

    noteBeats(before, { impact: 0, land: 0, settle: 0 });
    stage.present(before, vi.fn());

    // Repeated AI trigger resolves quickly (capped to 120ms)
    noteBeats(afterOne, { impact: 0, land: 0, settle: 0 });
    const burstReady = vi.fn();
    stage.present(afterOne, burstReady);
    vi.advanceTimersByTime(119);
    expect(burstReady).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(burstReady).toHaveBeenCalledTimes(1);

    // Distinct single AI resolution (no matching item left on stack) keeps the full 2000ms delay
    const singleBefore: GameView = { turn: 5, players, stack: { s1: { id: 's1', name: 'Murder', controllerId: 'ai1' } } };
    noteBeats(singleBefore, { impact: 0, land: 0, settle: 0 });
    stage.present(singleBefore, vi.fn());
    noteBeats(empty, { impact: 0, land: 0, settle: 0 });
    const singleReady = vi.fn();
    stage.present(empty, singleReady);
    vi.advanceTimersByTime(1999);
    expect(singleReady).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(singleReady).toHaveBeenCalledTimes(1);
  });
});

describe('unreactable stack holds', () => {
  const players = (myPriority: boolean): PlayerView[] => [
    { playerId: 'me', name: 'You', isHuman: true, hasPriority: myPriority, battlefield: { a: { id: 'a' }, b: { id: 'b' } } },
    { playerId: 'opp', name: 'Opp', isHuman: true, hasPriority: !myPriority, battlefield: { c: { id: 'c' } } },
  ];

  it('detects counterspells and board wipes while keeping repeated fast-batch copies snappy', () => {
    const counter = { id: 'cs', name: 'Counterspell', rules: ['Counter target spell.'] };
    const bolt = { id: 'b1', name: 'Lightning Bolt', rules: ['Deal 3 damage to any target.'] };
    const wipe = { id: 'w1', name: 'Wrath of God', rules: ['Destroy all creatures.'] };

    // Counterspell cast while local player does not have priority
    const empty: GameView = { myPlayerId: 'me', players: players(false), stack: {} };
    const counterCast: GameView = { myPlayerId: 'me', players: players(false), stack: { cs: counter, b1: bolt } };
    expect(isUnreactableStackBeat(empty, counterCast, true)).toBe(true);

    // Same spell cast while player DOES have priority: no delay before showing Resolve button
    const counterPriority: GameView = { myPlayerId: 'me', players: players(true), stack: { cs: counter, b1: bolt } };
    expect(isUnreactableStackBeat(empty, counterPriority, true)).toBe(false);

    // Resolution removes both counterspell and countered spell
    expect(isUnreactableStackBeat(counterCast, empty, true)).toBe(true);

    // Board wipe leaves stack
    const wipeOnStack: GameView = { myPlayerId: 'me', players: players(false), stack: { w1: wipe } };
    expect(isUnreactableStackBeat(wipeOnStack, empty, true)).toBe(true);

    // Repeated identical triggers skip the unreactable hold when fastResolveStack is on
    const trig = (id: string) => ({
      id,
      name: 'Ability',
      mageObjectType: 'ABILITY_STACK_FROM_CARD' as const,
      isAbility: true,
      controllerId: 'opp',
      rules: ['Deal 2 damage to each opponent.'],
      sourceCard: { name: 'Purphoros' },
    });
    const beforeBurst: GameView = { myPlayerId: 'me', players: players(false), stack: { t1: trig('t1'), t2: trig('t2') } };
    const afterBurst: GameView = { myPlayerId: 'me', players: players(false), stack: { t2: trig('t2') } };
    expect(isUnreactableStackBeat(beforeBurst, afterBurst, true)).toBe(false);
    expect(isUnreactableStackBeat(beforeBurst, afterBurst, false)).toBe(true);
  });

  it('holds unreactable stack resolution for UNREACTABLE_HOLD_MS when enabled', () => {
    const stage = createTablePlayback({ holdUnreactableStack: true, fastResolveStack: true });
    const wipeView: GameView = {
      myPlayerId: 'me',
      players: players(true),
      stack: { w1: { id: 'w1', name: 'Wrath of God', rules: ['Destroy all creatures.'] } },
    };
    const resolvedView: GameView = { myPlayerId: 'me', players: players(false), stack: {} };
    noteBeats(wipeView, { impact: 0, land: 0, settle: 0 });
    stage.present(wipeView, vi.fn());

    noteBeats(resolvedView, { impact: 0, land: 0, settle: 0 });
    const ready = vi.fn();
    stage.present(resolvedView, ready);
    vi.advanceTimersByTime(UNREACTABLE_HOLD_MS - 1);
    expect(ready).not.toHaveBeenCalled();
    vi.advanceTimersByTime(1);
    expect(ready).toHaveBeenCalledTimes(1);
  });
});
