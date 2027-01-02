import { describe, expect, test } from 'vitest';
import type { GameView } from '../../protocol/generated/views';
import { askedAboutCards, cleanRevealTitle, NO_REVEALS, rememberReveals, revealGroups, revealLabel, revealSeat } from './reveals';

const view: GameView = {
  myPlayerId: 'me',
  players: [
    { playerId: 'me', graveyard: { g1: { id: 'g1', name: 'Opt', expansionSetCode: 'DOM', cardNumber: '60' } } },
    { playerId: 'them' },
  ],
  revealed: [
    { name: 'Duress [1a2] [3]', cards: { h1: { id: 'h1', name: 'Shock', ownerId: 'them' }, h2: { id: 'h2', name: 'Forest', ownerId: 'them' } } },
    { name: 'Empty', cards: {} },
  ],
  lookedAt: [
    { name: 'Opt [9f0]', cards: { l1: { id: 'l1', expansionSetCode: 'M21', cardNumber: '12' }, g1: { id: 'g1' } } },
  ],
};

describe('revealed and looked-at cards', () => {
  test('titles lose object ids and zone counters', () => {
    expect(cleanRevealTitle('Duress [1a2] [3]')).toBe('Duress');
    expect(cleanRevealTitle("<font color='red'>Thoughtseize</font> [abc] reveals")).toBe('Thoughtseize reveals');
    expect(cleanRevealTitle(undefined)).toBe('');
  });

  test('groups carry their cards, owner and a stable key; empty reveals are skipped', () => {
    const groups = revealGroups(view);
    expect(groups).toHaveLength(2);
    expect(groups[0]).toMatchObject({ kind: 'revealed', title: 'Duress', ownerId: 'them' });
    expect(groups[0].cards.map((card) => card.name)).toEqual(['Shock', 'Forest']);
    expect(revealGroups(view)[0].key).toBe(groups[0].key);
    expect(revealLabel(groups[0])).toBe('Revealed: Duress');
  });

  test('looked-at cards use the full card when the game shows it elsewhere, else their printing', () => {
    const looked = revealGroups(view)[1];
    expect(looked.kind).toBe('lookedAt');
    expect(revealLabel(looked)).toBe('Looked at: Opt');
    expect(looked.cards[0]).toEqual({ id: 'l1', expansionSetCode: 'M21', cardNumber: '12', usesVariousArt: undefined });
    expect(looked.cards[1].name).toBe('Opt');
  });

  test('a look at the top card the library already shows face up is not repeated as a strip (Realmwalker)', () => {
    const withTop: GameView = {
      ...view,
      players: [{ playerId: 'me', topCard: { id: 't1', name: 'Grizzly Bears' } }],
      lookedAt: [{ name: 'Top card of your library', cards: { t1: { id: 't1' } } }, ...(view.lookedAt ?? [])],
    };
    expect(revealGroups(withTop).filter((group) => group.kind === 'lookedAt').map((group) => group.title)).toEqual(['Opt']);
  });

  test('a group sits at its owner\'s seat, or the viewer\'s', () => {
    const [revealed, looked] = revealGroups(view);
    const seats = new Set(['me', 'them']);
    expect(revealSeat(revealed, seats, 'me')).toBe('them');
    expect(revealSeat(looked, seats, 'me')).toBe('me');
    expect(revealGroups(null)).toEqual([]);
  });
});

describe('askedAboutCards', () => {
  const view = {
    lookedAt: [
      { name: 'Opt [9f0] [2]', cards: { o: { id: 'o', expansionSetCode: 'XLN', cardNumber: '65' } } },
      { name: 'Elvish Rejuvenator [1a2] [3]', cards: { f: { id: 'f', expansionSetCode: 'M19', cardNumber: '180' }, c: { id: 'c', expansionSetCode: 'M19', cardNumber: '1' } } },
    ],
  } as unknown as GameView;
  const ask = (secondMessage?: string) => ({ kind: 'ask', options: secondMessage ? { secondMessage } : {} });

  test('finds the cards the source of the question looked at', () => {
    const group = askedAboutCards(ask("<font color='#ff0'>Elvish Rejuvenator [1a2]</font>"), revealGroups(view));
    expect(group?.cards.map((card) => card.id)).toEqual(['f', 'c']);
  });

  test('nothing for other questions, or a source that looked at nothing', () => {
    expect(askedAboutCards(ask('Llanowar Elves [777]'), revealGroups(view))).toBeNull();
    expect(askedAboutCards(ask(), revealGroups(view))).toBeNull();
    expect(askedAboutCards({ kind: 'target', options: { secondMessage: 'Elvish Rejuvenator [1a2]' } }, revealGroups(view))).toBeNull();
  });

  test('finds explored card via object_id or revealed card name (#569)', () => {
    const exploredView = {
      revealed: [{ name: 'Explored card', cards: { r1: { id: 'r1', name: 'Rubblebelt Maverick', expansionSetCode: 'MKM', cardNumber: '174' } } }],
    } as unknown as GameView;
    const groups = revealGroups(exploredView);
    const withId = {
      kind: 'ask',
      message: "Put <font color='#90EE90' object_id='r1'>Rubblebelt Maverick</font> [r1] in your graveyard?",
      text: 'Put Rubblebelt Maverick [r1] in your graveyard?',
      options: {},
    };
    expect(askedAboutCards(withId, groups, exploredView)?.cards.map((c) => c.name)).toEqual(['Rubblebelt Maverick']);

    const byName = {
      kind: 'ask',
      message: 'Put Rubblebelt Maverick in your graveyard?',
      text: 'Put Rubblebelt Maverick in your graveyard?',
      options: {},
    };
    expect(askedAboutCards(byName, groups, exploredView)?.cards.map((c) => c.name)).toEqual(['Rubblebelt Maverick']);
  });

  test('resolves second distinct explored card on multi-explore (Jadelight Ranger, #715)', () => {
    const firstView = {
      turn: 4,
      revealed: [{ name: 'Jadelight Ranger', cards: { e1: { id: 'e1', name: 'Llanowar Elves', expansionSetCode: 'DOM', cardNumber: '168' } } }],
    } as unknown as GameView;
    const secondView = {
      turn: 4,
      revealed: [{ name: 'Jadelight Ranger', cards: { e2: { id: 'e2', name: 'Ravenous Chupacabra', expansionSetCode: 'RIX', cardNumber: '82' } } }],
    } as unknown as GameView;
    const memory = rememberReveals(rememberReveals(NO_REVEALS, firstView), secondView);
    const secondPrompt = {
      kind: 'ask',
      message: "Put <font color='#696969' object_id='e2'>Ravenous Chupacabra</font> [e2] in your graveyard?",
      text: 'Put Ravenous Chupacabra [e2] in your graveyard?',
      options: {},
    };
    expect(askedAboutCards(secondPrompt, memory.groups, secondView)?.cards.map((c) => c.name)).toEqual(['Ravenous Chupacabra']);
  });

  test('finds cascaded exiled card via object_id in exile (#569)', () => {
    const cascadeView = {
      exiles: [{ c1: { id: 'c1', name: 'Lightning Bolt', expansionSetCode: 'M11', cardNumber: '149' } }],
    } as unknown as GameView;
    const prompt = {
      kind: 'ask',
      message: "Cast <font color='#FF6347' object_id='c1'>Lightning Bolt</font> without paying its mana cost?",
      text: 'Cast Lightning Bolt without paying its mana cost?',
      options: {},
    };
    expect(askedAboutCards(prompt, [], cascadeView)?.cards.map((c) => c.name)).toEqual(['Lightning Bolt']);
  });
});

describe('rememberReveals', () => {
  // Arachne, Psionic Weaver: the update right after the look lists the opponent's hand; the question that follows
  // ("choose a card type") and every later view come without it
  const looked = {
    turn: 3,
    lookedAt: [{ name: 'Arachne, Psionic Weaver [4b1]', cards: { h1: { id: 'h1', expansionSetCode: 'M21', cardNumber: '12' } } }],
  } as unknown as GameView;
  const after = { turn: 3 } as GameView;

  test('a look stays for the rest of the turn after the server stops listing it', () => {
    const memory = rememberReveals(rememberReveals(NO_REVEALS, looked), after);
    expect(memory.groups.map((group) => group.title)).toEqual(['Arachne, Psionic Weaver']);
    expect(memory.groups[0].cards.map((card) => card.id)).toEqual(['h1']);
  });

  test('views without reveals keep the same memory', () => {
    const memory = rememberReveals(NO_REVEALS, looked);
    expect(rememberReveals(memory, after)).toBe(memory);
  });

  test('a new turn forgets them', () => {
    const memory = rememberReveals(rememberReveals(NO_REVEALS, looked), { turn: 4 } as GameView);
    expect(memory.groups).toEqual([]);
  });

  test('a reveal listed again moves to the end, once', () => {
    const memory = rememberReveals(rememberReveals(rememberReveals(NO_REVEALS, looked), { ...view, turn: 3 }), looked);
    expect(memory.groups.map((group) => group.title)).toEqual(['Duress', 'Opt', 'Arachne, Psionic Weaver']);
  });
});
