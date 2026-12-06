import { deckStorage } from '../../core/decks/DeckStorageService';
import { formatRules, isCommanderFormat } from '../../core/decks/formats';
import { pickMetaDeck, type MetaDeck, type MetaTier } from '../../core/decks/metaDecks';
import type { DeckCardLists } from '../../core/decks/types';
import type { SharedDeck } from '../../protocol/generated/views';
import { api } from '../connection';
import { META_PREFIX, rosterOf, STARTER_PREFIX, useDecks } from './decks';
import { cardCount, MIN_DECK_SIZE, type RandomPool } from './play';
import { loadSharedDeck, SHARED_PREFIX, sharedDeckId } from './sharedDecks';

const FREEFORM = 'Constructed - Freeform';
const FREEFORM_COMMANDER = 'Variant Magic - Freeform Commander';

/** The AI's decks for a table, loaded on demand: the deck files and the picking stay out of the entry chunk. */

async function deckFile(path: string, name: string): Promise<DeckCardLists> {
  const response = await fetch(path);
  const text = response.ok ? await response.text() : '';
  if (!text || /^\s*</.test(text)) throw new Error(`Couldn't load the AI's deck (${name}).`);
  const { DeckSerializer } = await import('../../core/decks/DeckSerializer');
  const deck = DeckSerializer.importDeck(text);
  deck.name = name;
  return deck;
}

const starterDeck = (file: string, name: string) => deckFile(`/starter-decks/${encodeURIComponent(file)}`, name);
const metaDeck = (file: string, name: string) => deckFile(`/meta-decks/${encodeURIComponent(file)}`, name);

export interface AiDeckOptions {
  /** a game played in this format: random picks take its decks (the most played more often), and only its decks */
  format?: string | null;
  /** the format deck (its file) the player plays, which the AI doesn't get too */
  avoid?: string | null;
  pool?: RandomPool;
  /** the player's own deck (its roster id), which random picks leave out */
  own?: string | null;
  /** allowed meta-deck tiers for random picks (#383); undefined allows every tier */
  poolTiers?: readonly MetaTier[];
  /** allowed formats for random format-deck picks (#383); empty/undefined allows any matching format */
  poolFormats?: readonly string[];
  /** roster/meta/starter ids excluded from random AI picks (#383) */
  excludedIds?: readonly string[];
  /** whether random picks may draw from decks shared on the server */
  sharedPool?: 'off' | 'include' | 'only';
  /** preloaded shared deck summaries (fetched from the server when omitted and sharedPool !== 'off') */
  sharedDecks?: readonly SharedDeck[];
}

/** A saved deck worth a random seat: enough cards, and a commander if it plays one. */
function complete(deck: DeckCardLists, commander: boolean): boolean {
  if (!commander) return cardCount(deck.cards) >= MIN_DECK_SIZE;
  return deck.sideboard.length > 0 && cardCount(deck.cards) + cardCount(deck.sideboard) >= formatRules(deck.format).minDeck;
}

/**
 * Decks for the AI seats: each seat's pick (`chosenIds`, a roster id, or null), when it fits the game. The other
 * seats get random decks: from the starter pool, a game played in a format takes that format's decks (weighted by
 * recorded share, with a minimum weight of one), otherwise, or when they run out, starter decks of the same kind
 * (commander or not); the 'every' pool draws evenly from starters, format decks and the player's saved decks of the
 * right kind. Never the same deck twice while there are others.
 */
export async function aiDecks(
  chosenIds: readonly (string | null)[],
  count: number,
  commander: boolean,
  { format = null, avoid = null, pool = 'starters', own = null, poolTiers, poolFormats, excludedIds, sharedPool = 'off', sharedDecks }: AiDeckOptions = {},
): Promise<DeckCardLists[]> {
  const state = useDecks.getState();
  const freeform = !format || format === FREEFORM || format === FREEFORM_COMMANDER;
  const fits = (deckFormat: string | null | undefined, inFormat: string | null) =>
    isCommanderFormat(deckFormat) === commander && (!inFormat || inFormat === FREEFORM || inFormat === FREEFORM_COMMANDER || deckFormat === inFormat);
  const fitsShared = (deckFormat: string | null | undefined, inFormat: string | null) =>
    isCommanderFormat(deckFormat) === commander && (!inFormat || inFormat === FREEFORM || inFormat === FREEFORM_COMMANDER || !deckFormat || deckFormat === inFormat);
  const excluded = new Set(excludedIds ?? []);
  const allowedFormats = poolFormats && poolFormats.length > 0 ? new Set(poolFormats) : null;
  const metaAllowed = (deck: MetaDeck) =>
    !excluded.has(META_PREFIX + deck.file)
    && (poolTiers === undefined || poolTiers.includes(deck.tier))
    && (!allowedFormats || allowedFormats.has(deck.format));
  // roster ids already dealt; the player's own format deck isn't dealt to the AI too
  const taken = new Set<string>(avoid ? [META_PREFIX + avoid] : []);
  const failed = new Set<string>();
  const sharedList = sharedPool === 'off'
    ? []
    : (sharedDecks ?? await api.deckSharedList().catch(() => []));
  const sharedIds = sharedList
    .filter((deck): deck is SharedDeck & { owner: string; deckId: string } =>
      Boolean(deck.owner && deck.deckId && fitsShared(deck.format, freeform ? null : format) && !excluded.has(sharedDeckId(deck.owner, deck.deckId))))
    .map((deck) => sharedDeckId(deck.owner, deck.deckId));

  async function load(id: string, inFormat: string | null, random: boolean): Promise<DeckCardLists | null> {
    if (id.startsWith(META_PREFIX)) {
      const meta = state.metaDecks.find((deck) => META_PREFIX + deck.file === id);
      return meta && fits(meta.format, inFormat) ? metaDeck(meta.file, meta.name) : null;
    }
    if (id.startsWith(STARTER_PREFIX)) {
      const starter = state.starters.find((deck) => STARTER_PREFIX + deck.file === id);
      return starter && fits(starter.format, inFormat) ? starterDeck(starter.file, starter.name) : null;
    }
    if (id.startsWith(SHARED_PREFIX)) {
      // a deck shared on the server (#137): its owner's latest version
      const shared = await loadSharedDeck(id).catch(() => null);
      return shared && fitsShared(shared.format, inFormat) ? shared : null;
    }
    const saved = await deckStorage.loadDeck(id);
    // a draft stays out of random picks: it's still being built
    return saved && fits(saved.format, inFormat) && (!random || (complete(saved, commander) && !saved.draft)) ? saved : null;
  }

  async function randomSharedOnly(): Promise<DeckCardLists | null> {
    for (;;) {
      const open = sharedIds.filter((id) => !taken.has(id) && !failed.has(id));
      if (open.length === 0) return null;
      const id = open[Math.floor(Math.random() * open.length)];
      taken.add(id);
      const deck = await load(id, format, true);
      if (deck) return deck;
      failed.add(id);
    }
  }

  async function randomStarter(): Promise<DeckCardLists> {
    const allowedMeta = state.metaDecks.filter(metaAllowed);
    const fitting = state.starters.filter((starter) => fits(starter.format, null));
    const allowedStarters = fitting.filter((starter) => !excluded.has(STARTER_PREFIX + starter.file));
    const usable = allowedStarters.length > 0 ? allowedStarters : fitting;

    for (;;) {
      const metaTaken = new Set([...taken].filter((id) => id.startsWith(META_PREFIX)).map((id) => id.slice(META_PREFIX.length)));
      const openMetaCount = !freeform && format
        ? allowedMeta.filter((deck) => deck.format === format && !metaTaken.has(deck.file)).length
        : 0;
      const openShared = sharedPool === 'include'
        ? sharedIds.filter((id) => !taken.has(id) && !failed.has(id))
        : [];

      if (!freeform && format && (openMetaCount > 0 || openShared.length > 0)) {
        const pickShared = openShared.length > 0
          && (openMetaCount === 0 || Math.random() < openShared.length / (openShared.length + openMetaCount));
        if (pickShared) {
          const id = openShared[Math.floor(Math.random() * openShared.length)];
          taken.add(id);
          const shared = await load(id, format, true);
          if (shared) return shared;
          failed.add(id);
          continue;
        }
        const meta = pickMetaDeck(allowedMeta, format, metaTaken);
        if (meta) {
          taken.add(META_PREFIX + meta.file);
          return metaDeck(meta.file, meta.name);
        }
      }

      const starterCandidates = usable.map((starter) => ({ kind: 'starter' as const, id: STARTER_PREFIX + starter.file, starter }));
      const sharedCandidates = sharedPool === 'include'
        ? sharedIds.filter((id) => !failed.has(id)).map((id) => ({ kind: 'shared' as const, id }))
        : [];
      const combined = [...starterCandidates, ...sharedCandidates];
      const fresh = combined.filter((entry) => !taken.has(entry.id));
      const candidates = fresh.length > 0 ? fresh : combined;
      if (candidates.length === 0) throw new Error(commander ? 'No commander deck is available for the AI.' : 'No deck available for the AI.');
      const picked = candidates[Math.floor(Math.random() * candidates.length)];
      taken.add(picked.id);
      if (picked.kind === 'shared') {
        const shared = await load(picked.id, format, true);
        if (shared) return shared;
        failed.add(picked.id);
        continue;
      }
      return starterDeck(picked.starter.file, picked.starter.name);
    }
  }

  const everyIds = pool === 'every'
    ? [
      ...rosterOf(state).map((deck) => deck.id).filter((id) => id !== own && !excluded.has(id)),
      ...state.metaDecks.filter((deck) => fits(deck.format, format) && metaAllowed(deck)).map((deck) => META_PREFIX + deck.file),
      ...(sharedPool === 'include' ? sharedIds : []),
    ]
    : [];
  async function randomAny(): Promise<DeckCardLists> {
    for (;;) {
      const open = everyIds.filter((id) => !taken.has(id) && !failed.has(id));
      if (open.length === 0) return randomStarter();
      const id = open[Math.floor(Math.random() * open.length)];
      taken.add(id);
      const deck = await load(id, format, true);
      if (deck) return deck;
      failed.add(id);
    }
  }

  const decks: (DeckCardLists | null)[] = [];
  for (let seat = 0; seat < count; seat++) {
    const id = chosenIds[seat];
    const deck = id ? await load(id, null, false) : null;
    if (id && deck) taken.add(id);
    decks.push(deck);
  }
  for (let seat = 0; seat < count; seat++) {
    if (!decks[seat] && sharedPool === 'only') {
      decks[seat] = await randomSharedOnly();
    }
    decks[seat] ??= pool === 'every' ? await randomAny() : await randomStarter();
  }
  return decks as DeckCardLists[];
}
