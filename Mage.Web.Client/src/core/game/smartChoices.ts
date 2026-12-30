import type { CardView, ChoiceImpl, GameView } from '../../protocol/generated/views';

export interface ChoiceEntry {
  value: string;
  label: string;
}

export interface AnnotatedChoice extends ChoiceEntry {
  hints: string[];
  relevant: boolean;
}

export interface PartitionedChoices {
  /** Choices relevant to the current match / player's deck, in priority order. */
  relevant: AnnotatedChoice[];
  /** Every choice: relevant choices first, then the remaining options. */
  all: AnnotatedChoice[];
  /** True when the list is long enough and has relevant matches so collapsing behind "Show all" helps. */
  hasHiddenRest: boolean;
}

const MIN_COLLAPSE_SIZE = 8;

interface ClientTally {
  yourCommander: boolean;
  oppCommander: boolean;
  yourBoard: number;
  oppBoard: number;
  yourHand: number;
  inDeck: number;
  publicOff: number;
}

function emptyTally(): ClientTally {
  return {
    yourCommander: false,
    oppCommander: false,
    yourBoard: 0,
    oppBoard: 0,
    yourHand: 0,
    inDeck: 0,
    publicOff: 0,
  };
}

function scoreTally(t: ClientTally, preferOpponents: boolean): number {
  if (preferOpponents) {
    return (t.oppCommander ? 1000 : 0)
      + t.oppBoard * 120
      + t.publicOff * 45
      + (t.yourCommander ? 80 : 0)
      + t.yourBoard * 30
      + t.yourHand * 15
      + t.inDeck * 5;
  }
  return (t.yourCommander ? 1000 : 0)
    + t.yourBoard * 120
    + t.yourHand * 60
    + t.inDeck * 20
    + t.publicOff * 15
    + (t.oppCommander ? 90 : 0)
    + t.oppBoard * 25;
}

function tagsForTally(t: ClientTally, isName: boolean): string[] {
  const tags: string[] = [];
  if (t.yourCommander) tags.push('Your commander');
  if (t.oppCommander) tags.push("Opponent's commander");
  if (t.yourBoard > 0) tags.push(isName ? 'On your board' : `${t.yourBoard} on your board`);
  if (t.oppBoard > 0) tags.push(isName ? "On opponent's board" : `${t.oppBoard} on opponents' board`);
  if (t.yourHand > 0) tags.push(isName ? 'In your hand' : `${t.yourHand} in hand`);
  if (t.inDeck > 0) tags.push(isName ? 'In your deck' : `${t.inDeck} in your deck`);
  if (tags.length === 0 && t.publicOff > 0) tags.push('In graveyard/exile');
  return tags;
}

function stripTags(value: string | undefined): string {
  return (value ?? '').replace(/<[^>]+>/g, '').trim();
}

function isSubtypePrompt(message: string): boolean {
  return /creature type|planeswalker type|land type|subtype/i.test(message);
}

function isCardNamePrompt(message: string): boolean {
  return /card name|nonland.*name|noncreature.*name/i.test(message);
}

function collectClientTallies(
  entries: readonly ChoiceEntry[],
  message: string,
  view: GameView | null | undefined,
  myPlayerId: string | null | undefined,
  myDeckCards: readonly string[] | undefined,
): Map<string, ClientTally> {
  const tallies = new Map<string, ClientTally>();
  if ((!view && (!myDeckCards || myDeckCards.length === 0)) || entries.length <= MIN_COLLAPSE_SIZE) {
    return tallies;
  }

  const subtypeMode = isSubtypePrompt(message);
  const nameMode = !subtypeMode && isCardNamePrompt(message);
  if (!subtypeMode && !nameMode) {
    return tallies;
  }

  const byLower = new Map<string, string>();
  for (const entry of entries) {
    const clean = stripTags(entry.label).toLowerCase();
    if (clean && !byLower.has(clean)) byLower.set(clean, entry.value);
    const valLower = entry.value.toLowerCase();
    if (valLower && !byLower.has(valLower)) byLower.set(valLower, entry.value);
  }

  const record = (raw: string | undefined, updater: (t: ClientTally) => void) => {
    if (!raw) return;
    const key = byLower.get(raw.toLowerCase());
    if (!key) return;
    let tally = tallies.get(key);
    if (!tally) {
      tally = emptyTally();
      tallies.set(key, tally);
    }
    updater(tally);
  };

  const visitCard = (
    card: CardView,
    zone: 'battlefield' | 'hand' | 'command' | 'stack' | 'graveyard' | 'exile',
    mine: boolean,
  ) => {
    const isCommander = card.mageObjectType === 'COMMANDER'
      || (card.rules ?? []).some((rule) => /<b>(?:Commander|Oathbreaker)<\/b>/i.test(rule));
    const apply = (t: ClientTally) => {
      if (isCommander) {
        if (mine) t.yourCommander = true;
        else t.oppCommander = true;
      }
      if (zone === 'battlefield') {
        if (mine) t.yourBoard += 1;
        else t.oppBoard += 1;
      } else if (zone === 'hand' && mine) {
        t.yourHand += 1;
      } else if (zone === 'graveyard' || zone === 'exile' || zone === 'stack') {
        t.publicOff += 1;
      }
    };

    if (subtypeMode) {
      const seen = new Set<string>();
      for (const sub of card.subTypes ?? []) {
        const lower = sub.toLowerCase();
        if (seen.has(lower)) continue;
        seen.add(lower);
        record(sub, apply);
      }
    } else if (nameMode && card.name) {
      record(card.name, apply);
    }
  };

  if (view) {
    const meId = myPlayerId ?? view.myPlayerId ?? null;
    // Public stack
    for (const card of Object.values(view.stack ?? {})) {
      const mine = Boolean(meId && (card.ownerId ?? card.controllerId) === meId);
      visitCard(card, 'stack', mine);
    }
    // Own hand only (never opponent's hidden hand)
    for (const card of Object.values(view.myHand ?? {})) {
      visitCard(card, 'hand', true);
    }
    // Shared exiles
    for (const pile of view.exiles ?? []) {
      for (const card of Object.values(pile ?? {})) {
        const mine = Boolean(meId && (card.ownerId ?? card.controllerId) === meId);
        visitCard(card, 'exile', mine);
      }
    }
    for (const player of view.players ?? []) {
      const mine = Boolean(meId && player.playerId === meId);
      for (const card of Object.values(player.battlefield ?? {})) visitCard(card, 'battlefield', mine);
      for (const card of (player.commandList ?? []) as CardView[]) visitCard(card, 'command', mine);
      for (const card of Object.values(player.graveyard ?? {})) visitCard(card, 'graveyard', mine);
      for (const card of Object.values(player.exile ?? {})) visitCard(card, 'exile', mine);
    }
  }

  // Saved deck cards (only useful for card name prompts on client fallback)
  if (nameMode && myDeckCards) {
    for (const cardName of myDeckCards) {
      record(cardName, (t) => {
        t.inDeck += 1;
      });
    }
  }

  return tallies;
}

/**
 * Splits a choice list into match/deck-relevant choices and the full list.
 * Uses server-provided `choice.hintData` and `choice.sortData` first, and enriches from visible
 * `GameView` zones (plus the player's own deck card names) when hints are absent.
 */
export function partitionChoices(
  entries: readonly ChoiceEntry[],
  choice: ChoiceImpl,
  view?: GameView | null,
  myPlayerId?: string | null,
  myDeckCards?: readonly string[],
): PartitionedChoices {
  const message = stripTags(choice.message);
  const nameMode = !isSubtypePrompt(message) && isCardNamePrompt(message);
  const hasServerHints = Boolean(choice.hintData && Object.keys(choice.hintData).length > 0);
  const serverHints = choice.hintData ?? {};
  const sortData = choice.sortData;

  const clientTallies = hasServerHints
    ? new Map<string, ClientTally>()
    : collectClientTallies(entries, message, view, myPlayerId, myDeckCards);

  const annotated: (AnnotatedChoice & { score: number; originalIndex: number })[] = entries.map((entry, idx) => {
    const fromServer = serverHints[entry.value];
    if (fromServer && fromServer.length > 0) {
      return {
        ...entry,
        hints: fromServer,
        relevant: true,
        score: sortData && entry.value in sortData ? -sortData[entry.value] : 0,
        originalIndex: idx,
      };
    }
    const tally = clientTallies.get(entry.value);
    if (tally) {
      const tags = tagsForTally(tally, nameMode);
      if (tags.length > 0) {
        return {
          ...entry,
          hints: tags,
          relevant: true,
          score: scoreTally(tally, nameMode),
          originalIndex: idx,
        };
      }
    }
    return {
      ...entry,
      hints: [],
      relevant: false,
      score: Number.NEGATIVE_INFINITY,
      originalIndex: idx,
    };
  });

  const relevantItems = annotated.filter((item) => item.relevant);
  const restItems = annotated.filter((item) => !item.relevant);

  if (sortData) {
    relevantItems.sort((a, b) => {
      const sa = sortData[a.value] ?? Number.MAX_SAFE_INTEGER;
      const sb = sortData[b.value] ?? Number.MAX_SAFE_INTEGER;
      return sa !== sb ? sa - sb : a.originalIndex - b.originalIndex;
    });
  } else {
    relevantItems.sort((a, b) => (b.score !== a.score ? b.score - a.score : a.originalIndex - b.originalIndex));
  }

  const relevant: AnnotatedChoice[] = relevantItems.map(({ value, label, hints, relevant: isRel }) => ({ value, label, hints, relevant: isRel }));
  const rest: AnnotatedChoice[] = restItems.map(({ value, label, hints, relevant: isRel }) => ({ value, label, hints, relevant: isRel }));
  const all = [...relevant, ...rest];

  const hasHiddenRest = relevant.length > 0 && rest.length > 0 && all.length > MIN_COLLAPSE_SIZE;
  return { relevant, all, hasHiddenRest };
}
