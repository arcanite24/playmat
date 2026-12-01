import { describe, expect, it } from 'vitest';
import type { CardView } from '../../protocol/generated/views';
import { applyHandOrder, reorderHandIds, sortHand } from './handOrder';

const card = (name: string, manaValue: number, extra: Partial<CardView> = {}): CardView => ({ id: name, name, manaValue, ...extra });

describe('sortHand', () => {
  it('puts lands first, then mana value, then color, then name', () => {
    const hand = [
      card('Shock', 1, { color: { red: true } }),
      card('Forest', 0, { cardTypes: ['LAND'] }),
      card('Divination', 3, { color: { blue: true } }),
      card('Ornithopter', 0, { cardTypes: ['ARTIFACT', 'CREATURE'] }),
      card('Healing Salve', 1, { color: { white: true } }),
      card('Boros Charm', 2, { color: { red: true, white: true } }),
      card('Lightning Helix', 2, { color: { red: true, white: true } }),
    ];
    expect(sortHand(hand).map((entry) => entry.name)).toEqual([
      'Forest', 'Ornithopter', 'Healing Salve', 'Shock', 'Boros Charm', 'Lightning Helix', 'Divination',
    ]);
  });
});

describe('applyHandOrder and reorderHandIds', () => {
  it('orders hand cards by custom order and appends newly drawn cards', () => {
    const cards = [card('Plains', 0), card('Island', 0), card('Swamp', 0), card('Mountain', 0)];
    const ordered = applyHandOrder(cards, ['Swamp', 'Plains']);
    expect(ordered.map((c) => c.id)).toEqual(['Swamp', 'Plains', 'Island', 'Mountain']);
  });

  it('moves a dragged card to its target index', () => {
    expect(reorderHandIds(['a', 'b', 'c', 'd'], 0, 2)).toEqual(['b', 'c', 'a', 'd']);
    expect(reorderHandIds(['a', 'b', 'c', 'd'], 3, 1)).toEqual(['a', 'd', 'b', 'c']);
    expect(reorderHandIds(['a', 'b', 'c'], 1, 1)).toEqual(['a', 'b', 'c']);
  });
});
