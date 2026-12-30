import { describe, expect, test } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { commanderPalette, detectCommanderCasts, detectCommanderLandings } from './commanderCast';

function viewWith(patch: Partial<GameView>): GameView {
  return {
    turn: 4,
    myPlayerId: 'p1',
    players: [
      {
        playerId: 'p1',
        name: 'Alice',
        commandList: [{ id: 'cmd-1', cardId: 'card-cmd-1', name: 'Atraxa, Grand Unifier', mageObjectType: 'COMMANDER', rules: ['<b>Commander</b> 1 time played from the command zone.'], color: { white: true, blue: true, black: true, green: true } }],
        battlefield: {},
      },
      {
        playerId: 'p2',
        name: 'Bob',
        commandList: [],
        battlefield: {},
      },
    ],
    stack: {},
    ...patch,
  };
}

describe('commanderCast', () => {
  test('computes color-identity palettes including mono, dual, multicolor, colorless, and frame accent', () => {
    expect(commanderPalette({ color: { red: true } }).label).toBe('Red');
    expect(commanderPalette({ color: { blue: true, black: true } }).label).toBe('Blue / Black');
    expect(commanderPalette({ color: { white: true, blue: true, black: true } }).label).toBe('Multicolor');
    expect(commanderPalette({ color: {} }).label).toBe('Colorless');
    expect(commanderPalette({ color: { red: true } }, 'cmd-phyrexian').primary).toBe('#c5d6b8');
  });

  test('detects newly cast commander spell entering stack and suppresses initial view or abilities', () => {
    const prev = viewWith({ stack: {} });
    const next = viewWith({
      stack: {
        'stk-1': {
          id: 'stk-1',
          cardId: 'card-cmd-1',
          name: 'Atraxa, Grand Unifier',
          ownerId: 'p1',
          controllerId: 'p1',
          mageObjectType: 'SPELL',
          rules: ['<b>Commander</b> 2 times played from the command zone.'],
          color: { white: true, blue: true, black: true, green: true },
        },
        'ab-1': {
          id: 'ab-1',
          name: 'Atraxa, Grand Unifier',
          ownerId: 'p1',
          controllerId: 'p1',
          mageObjectType: 'ABILITY_STACK_FROM_CARD',
        },
      },
    });

    // Suppressed on initial view
    expect(detectCommanderCasts(null, next, 'p1')).toEqual([]);
    expect(detectCommanderCasts(viewWith({ turn: 0 }), next, 'p1')).toEqual([]);

    const casts = detectCommanderCasts(prev, next, 'p1');
    expect(casts).toHaveLength(1);
    expect(casts[0].name).toBe('Atraxa, Grand Unifier');
    expect(casts[0].isMe).toBe(true);
    expect(casts[0].casts).toBe(2);
    expect(casts[0].tax).toBe(2);
    expect(casts[0].palette.label).toBe('Multicolor');
  });

  test('detects direct command-zone to battlefield entrance and commander landings', () => {
    const prev = viewWith({});
    const next = viewWith({
      players: [
        {
          playerId: 'p1',
          name: 'Alice',
          commandList: [],
          battlefield: {
            'perm-1': {
              id: 'perm-1',
              cardId: 'card-cmd-1',
              name: 'Atraxa, Grand Unifier',
              ownerId: 'p1',
              controllerId: 'p1',
              rules: ['<b>Commander</b> 1 time played from the command zone.'],
              color: { white: true, blue: true, black: true, green: true },
            },
          },
        },
      ],
    });

    const direct = detectCommanderCasts(prev, next, 'p1');
    expect(direct).toHaveLength(1);
    expect(direct[0].id).toBe('perm-1');

    const landings = detectCommanderLandings(prev, next);
    expect(landings).toHaveLength(1);
    expect(landings[0].id).toBe('perm-1');
    expect(landings[0].name).toBe('Atraxa, Grand Unifier');
  });
});
