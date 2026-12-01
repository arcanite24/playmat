import { describe, expect, it } from 'vitest';
import { summarizeCommanderPower } from './commanderPower';

describe('summarizeCommanderPower', () => {
  it('picks the lowest valid Commander bracket and strips markup from EDH power details', () => {
    const summary = summarizeCommanderPower(
      {
        valid: true,
        edhPowerLevel: 38,
        edhPowerDetails: ['+20 from <b>Urza, Lord High Artificer</b> (saltiest commander (+20))'],
        commanderBrackets: [
          {
            level: 1,
            valid: false,
            groups: [{ name: 'Game Changers', count: 2, max: 0, cards: ['Rhystic Study', 'Cyclonic Rift'] }],
          },
          {
            level: 2,
            valid: false,
            groups: [{ name: 'Game Changers', count: 2, max: 0, cards: ['Rhystic Study', 'Cyclonic Rift'] }],
          },
          {
            level: 3,
            valid: true,
            groups: [
              { name: 'Game Changers', count: 2, max: 3, cards: ['Rhystic Study', 'Cyclonic Rift'] },
              { name: 'Extra Turns', count: 0, max: 3, cards: [] },
            ],
          },
        ],
      },
      true,
    );

    expect(summary).toEqual({
      bracket: 3,
      groups: [{ name: 'Game Changers', count: 2, max: 3, cards: ['Rhystic Study', 'Cyclonic Rift'] }],
      powerLevel: 38,
      powerDetails: ['+20 from Urza, Lord High Artificer (saltiest commander (+20))'],
    });
  });

  it('returns null for non-Commander formats', () => {
    expect(summarizeCommanderPower({ valid: true, edhPowerLevel: 5, commanderBrackets: [{ level: 1, valid: true }] }, false)).toBeNull();
  });
});
