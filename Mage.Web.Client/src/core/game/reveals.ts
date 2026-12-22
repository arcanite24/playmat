import type { CardView, GameView } from '../../protocol/generated/views';

/**
 * Cards revealed to everyone, and cards only this player looked at, as the server lists them in the game view, named
 * after what revealed them ("Duress [1a2] [3]"). The server lists each one in a single update only (it forgets them
 * once that update is sent), so the client remembers them for the rest of the turn (rememberReveals).
 */
export interface RevealGroup {
  /** stable while the same cards stay revealed by the same source */
  key: string;
  kind: 'revealed' | 'lookedAt';
  title: string;
  /** the server's name for the group, ids included */
  source: string;
  /** whose cards they are (the owner of the first card), when known */
  ownerId: string | null;
  cards: CardView[];
}

/** "Duress [1a2] [3]" -> "Duress": object ids and zone counters mean nothing to the player. */
export function cleanRevealTitle(name: string | undefined): string {
  return (name ?? '').replace(/<[^>]*>/g, '').replace(/\s*\[[0-9a-f]{3}\]/gi, '').replace(/\s*\[\d+\]/g, '').replace(/\s+/g, ' ').trim();
}

/** Every full card view in the game, by id: looked-at cards only carry their printing, the rest is found here. */
function knownCards(view: GameView): Map<string, CardView> {
  const known = new Map<string, CardView>();
  const add = (cards: Record<string, CardView> | undefined) => {
    for (const [id, card] of Object.entries(cards ?? {})) {
      if (card && typeof card === 'object') known.set(card.id ?? id, card);
    }
  };
  add(view.myHand);
  add(view.stack);
  for (const player of view.players ?? []) {
    add(player.graveyard);
    add(player.exile);
    add(player.battlefield);
  }
  for (const zone of view.exiles ?? []) add(zone);
  for (const revealed of view.revealed ?? []) add(revealed.cards);
  return known;
}

export function revealGroups(view: GameView | null | undefined): RevealGroup[] {
  if (!view) return [];
  const known = knownCards(view);
  const groups: RevealGroup[] = [];
  for (const revealed of view.revealed ?? []) {
    const cards = Object.entries(revealed.cards ?? {}).map(([id, card]) => ({ ...card, id: card.id ?? id }));
    if (cards.length === 0) continue;
    groups.push({
      key: `revealed|${revealed.name ?? ''}|${cards.map((card) => card.id).join(',')}`,
      kind: 'revealed',
      title: cleanRevealTitle(revealed.name),
      source: revealed.name ?? '',
      ownerId: cards[0].ownerId ?? null,
      cards,
    });
  }
  // a top card this player may look at any time (Realmwalker) shows face up on their library; the server also sends
  // it as a look on every update, which would only flash a strip
  const myTop = (view.players ?? []).find((player) => player.playerId === view.myPlayerId)?.topCard?.id;
  for (const looked of view.lookedAt ?? []) {
    const cards = Object.entries(looked.cards ?? {}).map(([id, entry]): CardView => {
      const cardId = entry.id ?? id;
      const full = entry as CardView;
      const knownCard = known.get(cardId);
      if (knownCard) return { ...knownCard, ...full, id: cardId };
      return { ...full, id: cardId, expansionSetCode: entry.expansionSetCode, cardNumber: entry.cardNumber, usesVariousArt: entry.usesVariousArt };
    });
    if (cards.length === 0 || (myTop && cards.every((card) => card.id === myTop))) continue;
    groups.push({
      key: `lookedAt|${looked.name ?? ''}|${cards.map((card) => card.id).join(',')}`,
      kind: 'lookedAt',
      title: cleanRevealTitle(looked.name),
      source: looked.name ?? '',
      ownerId: cards[0].ownerId ?? null,
      cards,
    });
  }
  return groups;
}

/** What the client remembers of this turn's reveals and looks (see rememberReveals). */
export interface RevealMemory {
  turn: number | null;
  groups: RevealGroup[];
}

export const NO_REVEALS: RevealMemory = { turn: null, groups: [] };

/** Enough for a busy turn; older reveals drop off first. */
const MAX_REMEMBERED = 20;

/**
 * The reveals and looks of this turn after one more view. The server lists a look in the one update it sends right
 * after it ("look at an opponent's hand, then choose a card type": the question that follows comes without it), so
 * each group stays until the turn ends; one listed again moves to the end, as the newest.
 */
export function rememberReveals(previous: RevealMemory, view: GameView | null | undefined): RevealMemory {
  if (!view) return previous;
  const turn = view.turn ?? null;
  const current = revealGroups(view);
  const sameTurn = previous.turn === turn;
  if (sameTurn && current.length === 0) return previous;
  const byKey = new Map((sameTurn ? previous.groups : []).map((group) => [group.key, group]));
  for (const group of current) {
    byKey.delete(group.key);
    byKey.set(group.key, group);
  }
  return { turn, groups: [...byKey.values()].slice(-MAX_REMEMBERED) };
}

/** Short label for a group: "Revealed: Duress", "Looked at: Opt". */
export function revealLabel(group: RevealGroup): string {
  const verb = group.kind === 'revealed' ? 'Revealed' : 'Looked at';
  return group.title ? `${verb}: ${group.title}` : verb;
}

/**
 * Which seat a group is shown at: its owner's when that player is at the table, otherwise the viewer's own (cards
 * looked at come without an owner, and only this player saw them).
 */
export function revealSeat(group: RevealGroup, seats: ReadonlySet<string>, myPlayerId: string | null): string | null {
  if (group.ownerId && seats.has(group.ownerId)) return group.ownerId;
  return myPlayerId;
}

/**
 * The cards a yes/no question is about:
 * 1) cards directly named via `object_id='...'` in the prompt's message (Explore, Cascade, Discover, Miracle...),
 * 2) the group revealed/looked at by the source in `options.secondMessage` (Elvish Rejuvenator, Curator of Destinies),
 * 3) a revealed/looked-at card whose name appears in the prompt's plain text (fallback when no object_id is embedded).
 */
export function askedAboutCards(
  prompt: { kind: string; message?: string; text?: string; options: Record<string, unknown> } | null | undefined,
  groups: readonly RevealGroup[],
  view?: GameView | null,
): RevealGroup | null {
  if (prompt?.kind !== 'ask') return null;

  const message = typeof prompt.message === 'string' ? prompt.message : '';
  const ids = [...message.matchAll(/object_id=['"]([^'"]+)['"]/gi)].map((match) => match[1]);
  if (ids.length > 0) {
    const byId = new Map<string, CardView>();
    if (view) {
      for (const [id, card] of knownCards(view)) byId.set(id, card);
    }
    for (const group of groups) {
      for (const card of group.cards) if (card.id) byId.set(card.id, card);
    }
    const found: CardView[] = [];
    const seen = new Set<string>();
    for (const id of ids) {
      const card = byId.get(id);
      if (card && !seen.has(id)) {
        seen.add(id);
        found.push(card);
      }
    }
    if (found.length > 0) {
      return { key: `asked|${found.map((c) => c.id).join(',')}`, kind: 'revealed', title: '', source: '', ownerId: found[0].ownerId ?? null, cards: found };
    }
  }

  const source = typeof prompt.options.secondMessage === 'string' ? prompt.options.secondMessage.replace(/<[^>]*>/g, '') : '';
  const objectId = /\[([0-9a-f]{3})\]/i.exec(source)?.[1]?.toLowerCase();
  if (objectId) {
    const matching = groups.filter((group) => group.source.toLowerCase().includes(`[${objectId}]`));
    if (matching.length > 0) return matching[matching.length - 1];
  }

  const text = (prompt.text ?? message.replace(/<[^>]*>/g, '')).toLowerCase();
  if (text) {
    for (let i = groups.length - 1; i >= 0; i--) {
      const group = groups[i];
      if (group.cards.length === 1 && group.cards[0].name && text.includes(group.cards[0].name.toLowerCase())) {
        return group;
      }
    }
  }
  return null;
}
