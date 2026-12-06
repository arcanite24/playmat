// @vitest-environment happy-dom
import { afterEach, describe, expect, test, vi } from 'vitest';
import { deckStorage } from '../../core/decks/DeckStorageService';
import type { DeckCardLists } from '../../core/decks/types';
import type { MetaDeck } from '../../core/decks/metaDecks';
import { useDecks, type RosterDeck, type StarterDeck } from './decks';
import { aiDecks } from './aiDecks';
import { goldfishDeck } from './play';

describe('goldfishDeck', () => {
  test('is only lands, so the goldfish never casts anything', () => {
    const deck = goldfishDeck(false);
    expect(deck.cards).toEqual([{ cardName: 'Plains', amount: 60 }]);
    expect(deck.sideboard).toEqual([]);
  });

  test('has a commander for a commander game, with a hundred cards in all', () => {
    const deck = goldfishDeck(true);
    const total = [...deck.cards, ...deck.sideboard].reduce((sum, card) => sum + card.amount, 0);
    expect(total).toBe(100);
    expect(deck.sideboard).toHaveLength(1);
  });
});

const COMMANDER = 'Variant Magic - Commander';
const starter = (file: string, format?: string): StarterDeck => ({ file, name: file, cards: 100, cover: { name: '', setCode: '', cardNumber: '' }, format });
const meta = (file: string, format: string, tier: MetaDeck['tier'] = 'meta'): MetaDeck => ({ file, name: file, format, tier, share: 1, cards: 100, cover: { name: '', setCode: '', cardNumber: '' }, source: '' });
const saved = (id: string): RosterDeck => ({ id, name: id, note: '', cardCount: 100, cover: null, colors: [], starter: null, tags: [], draft: false });
const commanderDeck = (name: string): DeckCardLists => ({ name, format: COMMANDER, cards: [{ cardName: 'Forest', amount: 99 }], sideboard: [{ cardName: 'Ghalta, Primal Hunger', amount: 1 }] });

/** The shipped decks (starter and format files) and the player's saved ones, with every .dck file a list of Forests. */
function library(state: { starters: StarterDeck[]; metaDecks: MetaDeck[]; saved?: RosterDeck[] }, savedLists: Record<string, DeckCardLists> = {}) {
  useDecks.setState({ saved: [], ...state });
  vi.spyOn(globalThis, 'fetch').mockImplementation(async () => new Response('99 Forest\nSB: 1 Ghalta, Primal Hunger'));
  vi.spyOn(deckStorage, 'loadDeck').mockImplementation(async (id) => savedLists[id] ?? null);
}

describe('aiDecks', () => {
  afterEach(() => vi.restoreAllMocks());

  test('each seat plays the deck picked for it, and a seat left random gets one that is not already at the table', async () => {
    library({ starters: [starter('a', COMMANDER), starter('b', COMMANDER), starter('duel')], metaDecks: [meta('m', COMMANDER)] });
    const decks = await aiDecks(['starter:a', null, 'meta:m'], 3, true);
    expect(decks.map((deck) => deck.name)).toEqual(['a', 'b', 'm']);
  });

  test('a picked deck of the wrong kind is replaced by a random one', async () => {
    library({ starters: [starter('a', COMMANDER), starter('duel')], metaDecks: [] });
    const decks = await aiDecks(['starter:duel'], 1, true);
    expect(decks.map((deck) => deck.name)).toEqual(['a']);
  });

  test('the starter pool only deals starter decks in a casual game', async () => {
    library({ starters: [starter('a', COMMANDER), starter('b', COMMANDER), starter('c', COMMANDER)], metaDecks: [meta('m', COMMANDER)] });
    const decks = await aiDecks([], 3, true);
    expect(decks.map((deck) => deck.name).sort()).toEqual(['a', 'b', 'c']);
  });

  test('the every pool deals starters, format decks and saved decks, never the player\'s own or an incomplete one', async () => {
    library(
      { starters: [starter('a', COMMANDER), starter('duel')], metaDecks: [meta('m', COMMANDER), meta('modern', 'Constructed - Modern')], saved: [saved('mine'), saved('own'), saved('half')] },
      { mine: commanderDeck('mine'), own: commanderDeck('own'), half: { ...commanderDeck('half'), cards: [{ cardName: 'Forest', amount: 20 }] } },
    );
    const decks = await aiDecks([], 3, true, { pool: 'every', own: 'own' });
    expect(decks.map((deck) => deck.name).sort()).toEqual(['a', 'm', 'mine']);
  });

  test('poolTiers lets players turn off competitive meta lists in random picks (#383)', async () => {
    const MODERN = 'Constructed - Modern';
    library({
      starters: [starter('s1')],
      metaDecks: [
        meta('combo-meta', MODERN, 'meta'),
        meta('brew-rogue', MODERN, 'rogue'),
        meta('jank-fun', MODERN, 'fun'),
      ],
    });
    const decks = await aiDecks([], 2, false, { format: MODERN, poolTiers: ['rogue', 'fun'] });
    expect(decks.map((deck) => deck.name).sort()).toEqual(['brew-rogue', 'jank-fun']);
  });

  test('excludedIds and poolFormats filter random AI picks (#383)', async () => {
    const STANDARD = 'Constructed - Standard';
    const MODERN = 'Constructed - Modern';
    library({
      starters: [starter('keep-starter'), starter('ban-starter')],
      metaDecks: [
        meta('std-deck', STANDARD, 'fun'),
        meta('mod-deck', MODERN, 'fun'),
      ],
    });
    const decks = await aiDecks([], 2, false, {
      pool: 'every',
      poolFormats: [STANDARD],
      excludedIds: ['starter:ban-starter'],
    });
    expect(decks.map((deck) => deck.name).sort()).toEqual(['keep-starter', 'std-deck']);
  });

  test('sharedPool lets AI table fills draw from shared decks', async () => {
    const MODERN = 'Constructed - Modern';
    library({ starters: [starter('s1')], metaDecks: [] });
    const sharedDecks = [
      { owner: 'alice', deckId: 'd1', name: 'Shared Burn', format: MODERN, data: JSON.stringify({ name: 'Shared Burn', format: MODERN, cards: [{ cardName: 'Mountain', amount: 60 }], sideboard: [] }) },
      { owner: 'bob', deckId: 'd2', name: 'Shared Cmdr', format: COMMANDER, data: JSON.stringify({ name: 'Shared Cmdr', format: COMMANDER, cards: [{ cardName: 'Forest', amount: 99 }], sideboard: [{ cardName: 'Ghalta, Primal Hunger', amount: 1 }] }) },
    ];
    const { api } = await import('../connection');
    vi.spyOn(api, 'deckSharedGet').mockImplementation(async (owner, deckId) =>
      sharedDecks.find((entry) => entry.owner === owner && entry.deckId === deckId) ?? null);
    const decks = await aiDecks([], 1, false, { format: MODERN, sharedPool: 'only', sharedDecks });
    expect(decks.map((deck) => deck.name)).toEqual(['Shared Burn']);
  });

  test('sharedPool include mixes shared decks alongside meta decks and handles unloadable shared decks', async () => {
    const MODERN = 'Constructed - Modern';
    library({ starters: [starter('s1')], metaDecks: [meta('m1', MODERN)] });
    const sharedDecks = [
      { owner: 'alice', deckId: 'd1', name: 'Untyped Shared', format: '', data: JSON.stringify({ name: 'Untyped Shared', format: '', cards: [{ cardName: 'Mountain', amount: 60 }], sideboard: [] }) },
      { owner: 'broken', deckId: 'd2', name: 'Broken Shared', format: MODERN, data: '' },
    ];
    const { api } = await import('../connection');
    vi.spyOn(api, 'deckSharedGet').mockImplementation(async (owner, deckId) => {
      if (owner === 'broken') return null;
      return sharedDecks.find((entry) => entry.owner === owner && entry.deckId === deckId) ?? null;
    });
    // Math.random = 0 selects the shared branch first; Untyped Shared (empty format) is accepted alongside meta decks
    vi.spyOn(Math, 'random').mockReturnValue(0);
    const decks = await aiDecks([], 3, false, { format: MODERN, sharedPool: 'include', sharedDecks });
    expect(decks.map((deck) => deck.name)).toEqual(['Untyped Shared', 'm1', 's1']);
  });
});
