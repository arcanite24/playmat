// @vitest-environment happy-dom
import { cleanup, renderHook } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';
import type { PermanentView } from '../../protocol/generated/views';
import type { PlayerBoard } from './boardModel';
import { useAutoPay } from './useAutoPay';

const plains = {
  id: 'plains-1',
  name: 'Plains',
  tapped: false,
  cardTypes: ['LAND'],
  subTypes: ['PLAINS'],
  rules: ['({T}: Add {W}.)'],
} as unknown as PermanentView;

const board: PlayerBoard = {
  isMe: true,
  player: { playerId: 'me', graveyard: {} },
  front: [],
  back: [{ key: 'plains', lead: plains, members: [plains] }],
} as unknown as PlayerBoard;

function payState(sourceId: string, stackRules: string[] = []): GameSessionState {
  return {
    playerId: 'me',
    awaitingServer: false,
    view: {
      myHand: {},
      stack: { [sourceId]: { id: sourceId, rules: stackRules } },
    },
    interaction: {
      mode: 'payMana',
      clickable: new Map([['plains-1', { type: 'uuid', id: 'plains-1' }]]),
      prompt: {
        kind: 'playMana',
        text: 'Pay {W}',
        message: `Pay {W}<div class='x'><font object_id='${sourceId}'>Spell</font></div>`,
        isX: false,
      },
    },
  } as unknown as GameSessionState;
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('useAutoPay (#477)', () => {
  test('taps a plain land when enabled, and stays idle when disabled (e.g. Full Control)', () => {
    const click = vi.fn();
    const session = { click, respond: vi.fn() } as unknown as GameSession;
    const state = payState('spell-1');

    const { rerender } = renderHook(({ enabled }) => useAutoPay(session, state, board, enabled), {
      initialProps: { enabled: false },
    });
    vi.advanceTimersByTime(500);
    expect(click).not.toHaveBeenCalled();

    rerender({ enabled: true });
    vi.advanceTimersByTime(500);
    expect(click).toHaveBeenCalledWith('plains-1');
  });

  test('does not auto-tap for a Converge spell like Prismatic Ending', () => {
    const click = vi.fn();
    const session = { click, respond: vi.fn() } as unknown as GameSession;
    const state = payState('ending-1', [
      '<i>Converge</i> &mdash; Exile target nonland permanent if its mana value is less than or equal to the number of colors of mana spent to cast this spell.',
    ]);

    renderHook(() => useAutoPay(session, state, board, true, { afterX: true }));
    vi.advanceTimersByTime(500);
    expect(click).not.toHaveBeenCalled();
  });

  test('does not hijack Three Tree City mana color choice after auto-paying its {2} cost with a plain land (#595)', () => {
    const click = vi.fn();
    const respond = vi.fn().mockResolvedValue(undefined);
    const session = { click, respond } as unknown as GameSession;
    const payTwo: GameSessionState = {
      playerId: 'me',
      awaitingServer: false,
      view: { myHand: {}, stack: {} },
      interaction: {
        mode: 'payMana',
        clickable: new Map([['plains-1', { type: 'uuid', id: 'plains-1' }]]),
        prompt: { kind: 'playMana', text: 'Pay {1}', message: 'Pay {1}', isX: false },
      },
    } as unknown as GameSessionState;

    const { rerender } = renderHook(({ state }) => useAutoPay(session, state, board, true), {
      initialProps: { state: payTwo },
    });
    vi.advanceTimersByTime(500);
    expect(click).toHaveBeenCalledWith('plains-1');

    const threeTreeChoice: GameSessionState = {
      playerId: 'me',
      awaitingServer: false,
      view: { myHand: {}, stack: {} },
      interaction: {
        mode: 'chooseChoice',
        clickable: new Map(),
        prompt: {
          kind: 'chooseChoice',
          text: 'Choose the color of mana to add',
          choice: {
            required: true,
            manaColorChoice: true,
            choices: ['White', 'Blue', 'Black', 'Red', 'Green'],
          },
        },
      },
    } as unknown as GameSessionState;

    rerender({ state: threeTreeChoice });
    vi.advanceTimersByTime(500);
    expect(respond).not.toHaveBeenCalled();
  });

  test('auto-pays generic with Sulfurous Springs free {C} ability and answers chooseAbility with {C} (#597)', () => {
    const springs = {
      id: 'springs-1',
      name: 'Sulfurous Springs',
      tapped: false,
      cardTypes: ['LAND'],
      subTypes: [],
      rules: [
        '{T}: Add {C}.',
        '{T}: Add {B}. Sulfurous Springs deals 1 damage to you.',
        '{T}: Add {R}. Sulfurous Springs deals 1 damage to you.',
      ],
    } as unknown as PermanentView;
    const springsBoard: PlayerBoard = {
      isMe: true,
      player: { playerId: 'me', graveyard: {} },
      front: [],
      back: [{ key: 'springs', lead: springs, members: [springs] }],
    } as unknown as PlayerBoard;

    const click = vi.fn();
    const respond = vi.fn().mockResolvedValue(undefined);
    const session = { click, respond } as unknown as GameSession;
    const payGeneric: GameSessionState = {
      playerId: 'me',
      awaitingServer: false,
      view: { myHand: {}, stack: {} },
      interaction: {
        mode: 'payMana',
        clickable: new Map([['springs-1', { type: 'uuid', id: 'springs-1' }]]),
        prompt: { kind: 'playMana', text: 'Pay {1}', message: 'Pay {1}', isX: false },
      },
    } as unknown as GameSessionState;

    const { rerender } = renderHook(({ state }) => useAutoPay(session, state, springsBoard, true, { painful: false }), {
      initialProps: { state: payGeneric },
    });
    vi.advanceTimersByTime(500);
    expect(click).toHaveBeenCalledWith('springs-1');

    const askAbility: GameSessionState = {
      playerId: 'me',
      awaitingServer: false,
      view: { myHand: {}, stack: {} },
      interaction: {
        mode: 'chooseAbility',
        clickable: new Map(),
        prompt: {
          kind: 'chooseAbility',
          text: 'Choose mana ability',
          choices: [
            { id: 'c', text: '{T}: Add {C}.' },
            { id: 'b', text: '{T}: Add {B}. Sulfurous Springs deals 1 damage to you.' },
            { id: 'r', text: '{T}: Add {R}. Sulfurous Springs deals 1 damage to you.' },
          ],
        },
      },
    } as unknown as GameSessionState;

    rerender({ state: askAbility });
    expect(respond).toHaveBeenCalledWith({ type: 'uuid', id: 'c' });
  });

  test('spends floating pool mana before tapping lands (Cabal Coffers)', () => {
    const swamp = {
      id: 'swamp-1',
      name: 'Swamp',
      tapped: false,
      cardTypes: ['LAND'],
      subTypes: ['SWAMP'],
      rules: ['({T}: Add {B}.)'],
    } as unknown as PermanentView;
    const poolBoard: PlayerBoard = {
      isMe: true,
      player: { playerId: 'me', graveyard: {}, manaPool: { black: 4 } },
      front: [],
      back: [{ key: 'swamp', lead: swamp, members: [swamp] }],
    } as unknown as PlayerBoard;
    const state: GameSessionState = {
      playerId: 'me',
      awaitingServer: false,
      view: { myHand: {}, stack: {} },
      interaction: {
        mode: 'payMana',
        clickable: new Map([
          ['swamp-1', { type: 'uuid', id: 'swamp-1' }],
          ['pool:BLACK', { type: 'mana', id: 'pool:BLACK' }],
        ]),
        prompt: { kind: 'playMana', text: 'Pay {2}{B}', message: 'Pay {2}{B}', isX: false },
      },
    } as unknown as GameSessionState;
    const click = vi.fn();
    const session = { click, respond: vi.fn() } as unknown as GameSession;

    renderHook(() => useAutoPay(session, state, poolBoard, true));
    vi.advanceTimersByTime(500);
    expect(click).toHaveBeenCalledWith('pool:BLACK');
  });
});
