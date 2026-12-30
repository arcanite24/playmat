import { describe, expect, it } from 'vitest';
import type { CardView, GameClientMessage } from '../../protocol/generated/views';
import {
  buildOrderQueue,
  detectCardOrderPrompt,
  hasMixedLandsAndSpells,
  moveItem,
  resolveNextOrderId,
  reverseItems,
  sortCardsByMana,
  sortLandsLast,
} from './cardOrder';
import { parsePrompt } from './prompt';

const card = (id: string, name: string, extra: Partial<CardView> = {}): CardView => ({
  id,
  name,
  manaValue: 0,
  cardTypes: ['CREATURE'],
  ...extra,
});

const trigger = (id: string, sourceName: string, rule: string): CardView => ({
  id,
  name: sourceName,
  rules: [rule],
  cardTypes: [],
  superTypes: [],
  subTypes: [],
  manaCost: [],
  power: '',
  toughness: '',
  expansionSetCode: '',
  cardNumber: '',
  sourceName,
} as CardView);

function targetPrompt(message: string, targets: string[], extraOptions: Record<string, unknown> = {}, flag = true, cardsView1?: Record<string, CardView>) {
  return parsePrompt('GAME_TARGET', {
    message,
    flag,
    targets,
    min: 0,
    max: 0,
    ...(cardsView1 ? { cardsView1 } : {}),
    options: { queryType: 'PICK_TARGET', ...extraOptions },
  } as unknown as GameClientMessage);
}

describe('detectCardOrderPrompt', () => {
  const c1 = card('c1', 'Island', { cardTypes: ['LAND'], manaValue: 0 });
  const c2 = card('c2', 'Lightning Bolt', { cardTypes: ['INSTANT'], manaValue: 1 });
  const c3 = card('c3', 'Dragon', { cardTypes: ['CREATURE'], manaValue: 5 });

  it('detects Rust put_on_library TOP prompts', () => {
    const prompt = targetPrompt(
      'Select card ORDER to put on the TOP of your library (last one chosen will be topmost)',
      ['c1', 'c2', 'c3'],
    );
    const spec = detectCardOrderPrompt(prompt, [c1, c2, c3]);
    expect(spec?.kind).toBe('libraryTop');
    expect(spec?.sendDirection).toBe('reverse');
  });

  it('detects Rust put_on_library BOTTOM prompts', () => {
    const prompt = targetPrompt(
      'Select card ORDER to put on the BOTTOM of your library (last one chosen will be bottommost)',
      ['c1', 'c2', 'c3'],
    );
    const spec = detectCardOrderPrompt(prompt, [c1, c2, c3]);
    expect(spec?.kind).toBe('libraryBottom');
    expect(spec?.sendDirection).toBe('forward');
  });

  it('detects variant card ordering wording (Congregation at Dawn, Proteus Staff, Agonizing Memories)', () => {
    expect(detectCardOrderPrompt(targetPrompt('card to put on your library (last chosen will be on top)', ['c1', 'c2']), [c1, c2])?.kind).toBe('libraryTop');
    expect(detectCardOrderPrompt(targetPrompt('Select card to put on bottom of your library (last chosen will be on bottom)', ['c1', 'c2']), [c1, c2])?.kind).toBe('libraryBottom');
    expect(detectCardOrderPrompt(targetPrompt('card to put on the top of library (last chosen will be on top)', ['c1', 'c2']), [c1, c2])?.kind).toBe('libraryTop');
  });

  it('detects simultaneous trigger order prompts', () => {
    const t1 = trigger('T0.0', 'Soul Warden', 'Whenever another creature enters, you gain 1 life.');
    const t2 = trigger('T0.1', 'Sythis', 'Whenever you cast an enchantment spell, draw a card.');
    const prompt = targetPrompt(
      'Pick triggered ability (goes on the stack first, resolves last)',
      ['T0.0', 'T0.1'],
      { queryType: 'PICK_ABILITY' },
      true,
      { 'T0.0': t1, 'T0.1': t2 },
    );
    const spec = detectCardOrderPrompt(prompt, [t1, t2]);
    expect(spec?.kind).toBe('triggers');
    expect(spec?.sendDirection).toBe('reverse');
  });

  it('rejects non-ordering prompts, single cards, and optional prompts with Done', () => {
    const scry = targetPrompt('Select cards to PUT on the BOTTOM of your library (Scry)', ['c1', 'c2'], { 'UI.right.btn.text': 'Done' }, false);
    expect(detectCardOrderPrompt(scry, [c1, c2])).toBeNull();
    expect(detectCardOrderPrompt(targetPrompt('Select card ORDER to put on the TOP of your library (last one chosen will be topmost)', ['c1']), [c1])).toBeNull();
    expect(detectCardOrderPrompt(targetPrompt('Search your library', ['c1', 'c2']), [c1, c2])).toBeNull();
  });
});

describe('buildOrderQueue and resolveNextOrderId', () => {
  const a = card('a', 'Alpha');
  const b = card('b', 'Beta');
  const c = card('c', 'Gamma');

  it('maps libraryTop [A, B, C] to send [C, B] so A ends up topmost', () => {
    const prompt = targetPrompt('Select card ORDER to put on the TOP of your library (last one chosen will be topmost)', ['a', 'b', 'c']);
    const spec = detectCardOrderPrompt(prompt, [a, b, c])!;
    expect(buildOrderQueue([a, b, c], spec).map((i) => i.id)).toEqual(['c', 'b']);
  });

  it('maps libraryBottom [A, B, C] to send [A, B] so C ends up very bottom', () => {
    const prompt = targetPrompt('Select card ORDER to put on the BOTTOM of your library (last one chosen will be bottommost)', ['a', 'b', 'c']);
    const spec = detectCardOrderPrompt(prompt, [a, b, c])!;
    expect(buildOrderQueue([a, b, c], spec).map((i) => i.id)).toEqual(['a', 'b']);
  });

  it('maps triggers [T1, T2, T3] to send [T3, T2] and resolves renumbered trigger IDs by label', () => {
    const t1 = trigger('T0.0', 'Warden', 'Gain 1 life.');
    const t2 = trigger('T0.1', 'Sythis', 'Draw a card.');
    const t3 = trigger('T0.2', 'Purphoros', 'Deal 2 damage.');
    const prompt = targetPrompt(
      'Pick triggered ability (goes on the stack first, resolves last)',
      ['T0.0', 'T0.1', 'T0.2'],
      { queryType: 'PICK_ABILITY' },
      true,
      { 'T0.0': t1, 'T0.1': t2, 'T0.2': t3 },
    );
    const spec = detectCardOrderPrompt(prompt, [t1, t2, t3])!;
    const queue = buildOrderQueue([t1, t2, t3], spec);
    expect(queue.map((i) => i.id)).toEqual(['T0.2', 'T0.1']);

    // Server renumbers remaining triggers after T0.2 is placed on the stack
    const r0 = trigger('T0.0', 'Sythis', 'Draw a card.');
    const r1 = trigger('T0.1', 'Warden', 'Gain 1 life.');
    const nextPrompt = targetPrompt(
      'Pick triggered ability (goes on the stack first, resolves last)',
      ['T0.0', 'T0.1'],
      { queryType: 'PICK_ABILITY' },
      true,
      { 'T0.0': r0, 'T0.1': r1 },
    ) as Extract<ReturnType<typeof parsePrompt>, { kind: 'target' }>;
    expect(resolveNextOrderId(queue[1], spec, nextPrompt, [r0, r1])).toBe('T0.0');
  });
});

describe('reorder and sort helpers', () => {
  const land = card('l', 'Forest', { cardTypes: ['LAND'], manaValue: 0 });
  const cheap = card('s', 'Bolt', { cardTypes: ['INSTANT'], manaValue: 1 });
  const mid = card('m', 'Bear', { cardTypes: ['CREATURE'], manaValue: 2 });
  const big = card('b', 'Dragon', { cardTypes: ['CREATURE'], manaValue: 6 });

  it('moves and reverses items immutably', () => {
    expect(moveItem(['a', 'b', 'c'], 0, 2)).toEqual(['b', 'c', 'a']);
    expect(moveItem(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b']);
    expect(reverseItems(['a', 'b', 'c'])).toEqual(['c', 'b', 'a']);
  });

  it('sorts by mana value and moves lands last while detecting mixed lists', () => {
    const cards = [land, big, cheap, mid];
    expect(hasMixedLandsAndSpells(cards)).toBe(true);
    expect(hasMixedLandsAndSpells([cheap, mid])).toBe(false);
    expect(sortCardsByMana(cards, 'asc').map((c) => c.id)).toEqual(['l', 's', 'm', 'b']);
    expect(sortCardsByMana(cards, 'desc').map((c) => c.id)).toEqual(['b', 'm', 's', 'l']);
    expect(sortLandsLast(cards).map((c) => c.id)).toEqual(['b', 's', 'm', 'l']);
  });
});
