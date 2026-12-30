import type { CardView } from '../../protocol/generated/views';
import { isTriggerOrderPrompt, triggerLabel } from './autoAnswer';
import type { Prompt } from './prompt';

export type CardOrderKind = 'libraryTop' | 'libraryBottom' | 'triggers';

export interface CardOrderSpec {
  kind: CardOrderKind;
  title: string;
  subtitle: string;
  startLabel: string;
  endLabel: string;
  firstBadge: string;
  lastBadge: string;
  sendDirection: 'reverse' | 'forward';
}

export interface OrderQueueItem {
  id: string;
  matchKey: string;
}

const TOP_ORDER_RE = /card order to put on the top of|put on(?: the)? top of(?: your)? library.*last.*chosen|last.*chosen.*(?:topmost|on top)/i;
const BOTTOM_ORDER_RE = /card order to put on the bottom of|put on(?: the)? bottom of(?: your)? library.*last.*chosen|last.*chosen.*(?:bottommost|on bottom)/i;

const SPECS: Record<CardOrderKind, CardOrderSpec> = {
  libraryTop: {
    kind: 'libraryTop',
    title: 'Order top of library',
    subtitle: 'Drag or use arrows to arrange from next draw (#1) to deepest. Confirm once to place them all.',
    startLabel: 'Top · Next draw',
    endLabel: 'Deepest',
    firstBadge: 'Top',
    lastBadge: 'Deepest',
    sendDirection: 'reverse',
  },
  libraryBottom: {
    kind: 'libraryBottom',
    title: 'Order bottom of library',
    subtitle: 'Drag or use arrows to arrange from closest to top (#1) to very bottom. Confirm once to place them all.',
    startLabel: 'Closer to top',
    endLabel: 'Very bottom',
    firstBadge: 'Higher',
    lastBadge: 'Bottom',
    sendDirection: 'forward',
  },
  triggers: {
    kind: 'triggers',
    title: 'Order triggered abilities',
    subtitle: 'Drag or use arrows to arrange from resolves first (#1) to resolves last. Confirm once to stack them all.',
    startLabel: 'Resolves first',
    endLabel: 'Resolves last',
    firstBadge: 'First',
    lastBadge: 'Last',
    sendDirection: 'reverse',
  },
};

/** Detects a multi-step required ordering prompt that can be grouped into a single drag-and-drop sheet. */
export function detectCardOrderPrompt(
  prompt: Prompt | null | undefined,
  cards: readonly CardView[] | null | undefined,
): CardOrderSpec | null {
  if (!prompt || prompt.kind !== 'target' || !cards || cards.length < 2) return null;
  if (prompt.chosen.length > 0 || prompt.doneLabel !== null || !prompt.required) return null;

  const targetSet = new Set(prompt.targets);
  let selectable = 0;
  for (const card of cards) {
    if (card.id && targetSet.has(card.id)) selectable += 1;
  }
  if (selectable < 2) return null;

  const text = prompt.text;
  if (isTriggerOrderPrompt(prompt)) return SPECS.triggers;
  if (TOP_ORDER_RE.test(text)) return SPECS.libraryTop;
  if (BOTTOM_ORDER_RE.test(text)) return SPECS.libraryBottom;
  return null;
}

export function orderMatchKey(card: CardView, kind: CardOrderKind): string {
  if (kind === 'triggers') return triggerLabel(card);
  return card.id ?? '';
}

/**
 * Converts the visual left-to-right order into the sequence of picks the server expects.
 * The last remaining card is auto-placed by the server, so N - 1 items are queued.
 */
export function buildOrderQueue(orderedCards: readonly CardView[], spec: CardOrderSpec): OrderQueueItem[] {
  const n = orderedCards.length;
  if (n <= 1) return [];
  const items: OrderQueueItem[] = [];
  if (spec.sendDirection === 'reverse') {
    for (let i = n - 1; i >= 1; i--) {
      const card = orderedCards[i];
      items.push({ id: card.id ?? '', matchKey: orderMatchKey(card, spec.kind) });
    }
  } else {
    for (let i = 0; i <= n - 2; i++) {
      const card = orderedCards[i];
      items.push({ id: card.id ?? '', matchKey: orderMatchKey(card, spec.kind) });
    }
  }
  return items;
}

/**
 * Resolves the next queued item's live ID on the latest server prompt.
 * Triggers are renumbered (`T0.0`, `T0.1`, ...) on each step, so they fall back to matching by label.
 */
export function resolveNextOrderId(
  item: OrderQueueItem,
  spec: CardOrderSpec,
  prompt: Extract<Prompt, { kind: 'target' }>,
  cards: readonly CardView[],
): string | null {
  const targets = new Set(prompt.targets);
  if (spec.kind !== 'triggers') {
    return item.id && targets.has(item.id) ? item.id : null;
  }
  if (item.id && targets.has(item.id)) {
    const exact = cards.find((card) => card.id === item.id);
    if (exact && orderMatchKey(exact, 'triggers') === item.matchKey) return item.id;
  }
  const byKey = cards.find((card) => card.id && targets.has(card.id) && orderMatchKey(card, 'triggers') === item.matchKey);
  return byKey?.id ?? null;
}

export function moveItem<T>(items: readonly T[], fromIndex: number, toIndex: number): T[] {
  if (fromIndex < 0 || fromIndex >= items.length || toIndex < 0 || toIndex >= items.length || fromIndex === toIndex) {
    return [...items];
  }
  const next = [...items];
  const [moved] = next.splice(fromIndex, 1);
  next.splice(toIndex, 0, moved);
  return next;
}

export function reverseItems<T>(items: readonly T[]): T[] {
  return [...items].reverse();
}

export function sortCardsByMana(cards: readonly CardView[], direction: 'asc' | 'desc'): CardView[] {
  return cards
    .map((card, index) => ({ card, index, mv: card.manaValue ?? 0 }))
    .sort((a, b) => (direction === 'asc' ? a.mv - b.mv : b.mv - a.mv) || a.index - b.index)
    .map((entry) => entry.card);
}

function isLandCard(card: CardView): boolean {
  return (card.cardTypes ?? []).includes('LAND');
}

export function sortLandsLast(cards: readonly CardView[]): CardView[] {
  const nonlands: CardView[] = [];
  const lands: CardView[] = [];
  for (const card of cards) {
    if (isLandCard(card)) lands.push(card);
    else nonlands.push(card);
  }
  return [...nonlands, ...lands];
}

export function hasMixedLandsAndSpells(cards: readonly CardView[]): boolean {
  let hasLand = false;
  let hasNonland = false;
  for (const card of cards) {
    if (isLandCard(card)) hasLand = true;
    else hasNonland = true;
    if (hasLand && hasNonland) return true;
  }
  return false;
}
