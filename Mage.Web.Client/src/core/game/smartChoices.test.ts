import { describe, expect, test } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { partitionChoices } from './smartChoices';

const CREATURE_TYPES = ['Angel', 'Beast', 'Cat', 'Dragon', 'Elf', 'Faerie', 'Goblin', 'Human', 'Vampire', 'Zombie'];
const ENTRIES = CREATURE_TYPES.map((name) => ({ value: name, label: name }));

describe('smartChoices', () => {
  test('uses server hintData and sortData to partition relevant choices first', () => {
    const result = partitionChoices(ENTRIES, {
      message: 'Choose a creature type',
      hintData: {
        Goblin: ['2 on your board'],
        Elf: ['4 in your deck'],
        Vampire: ["1 on opponents' board"],
      },
      sortData: {
        Goblin: 0,
        Elf: 1,
        Vampire: 2,
      },
    });

    expect(result.hasHiddenRest).toBe(true);
    expect(result.relevant.map((c) => c.value)).toEqual(['Goblin', 'Elf', 'Vampire']);
    expect(result.relevant[0].hints).toEqual(['2 on your board']);
    expect(result.all.slice(0, 3).map((c) => c.value)).toEqual(['Goblin', 'Elf', 'Vampire']);
    expect(result.all).toHaveLength(CREATURE_TYPES.length);
  });

  test('falls back to visible GameView zones when server sends no hintData', () => {
    const view: GameView = {
      myPlayerId: 'p1',
      players: [
        {
          playerId: 'p1',
          battlefield: {
            b1: { id: 'b1', name: 'Llanowar Elves', ownerId: 'p1', subTypes: ['Elf', 'Druid'] as never },
          },
          commandList: [
            { id: 'c1', name: 'Krenko, Mob Boss', ownerId: 'p1', mageObjectType: 'COMMANDER', subTypes: ['Goblin', 'Warrior'] as never },
          ],
          graveyard: {},
          exile: {},
        },
        {
          playerId: 'p2',
          battlefield: {
            b2: { id: 'b2', name: 'Blood Artist', ownerId: 'p2', subTypes: ['Vampire'] as never },
          },
          commandList: [],
          graveyard: {},
          exile: {},
        },
      ],
      myHand: {
        h1: { id: 'h1', name: 'Goblin Piker', ownerId: 'p1', subTypes: ['Goblin', 'Warrior'] as never },
      },
    };

    const result = partitionChoices(ENTRIES, { message: 'Choose a creature type' }, view, 'p1');
    expect(result.hasHiddenRest).toBe(true);
    expect(result.relevant.map((c) => c.value)).toContain('Goblin');
    expect(result.relevant.map((c) => c.value)).toContain('Elf');
    expect(result.relevant.map((c) => c.value)).toContain('Vampire');
    expect(result.relevant[0].value).toBe('Goblin');
    expect(result.relevant[0].hints).toContain('Your commander');
    expect(result.relevant.map((c) => c.value)).not.toContain('Dragon');
  });

  test('uses deck card names fallback for card name prompts', () => {
    const names = ['Alpha', 'Beta', 'Gamma', 'Delta', 'Epsilon', 'Zeta', 'Eta', 'Theta', 'Sol Ring', 'Lightning Bolt'];
    const result = partitionChoices(
      names.map((n) => ({ value: n, label: n })),
      { message: 'Choose a nonland card name' },
      null,
      'p1',
      ['Lightning Bolt', 'Sol Ring'],
    );
    expect(result.hasHiddenRest).toBe(true);
    expect(result.relevant.map((c) => c.value)).toEqual(['Sol Ring', 'Lightning Bolt']);
    expect(result.relevant[0].hints).toEqual(['In your deck']);
  });

  test('never collapses short lists or lists with zero relevant matches', () => {
    const short = partitionChoices(
      [{ value: 'Elf', label: 'Elf' }, { value: 'Goblin', label: 'Goblin' }],
      { message: 'Choose a creature type', hintData: { Elf: ['1 on your board'] } },
    );
    expect(short.hasHiddenRest).toBe(false);

    const none = partitionChoices(ENTRIES, { message: 'Choose a creature type' }, null, 'p1');
    expect(none.hasHiddenRest).toBe(false);
    expect(none.relevant).toEqual([]);
  });
});
