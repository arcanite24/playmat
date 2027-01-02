import { useEffect, useRef, useState } from 'react';
import { isModeBanner, type CardImageRef } from '../../core/images/imageLinks';
import { imageResolver } from '../../core/images/useCardImage';
import type { CardView, GameView } from '../../protocol/generated/views';
import { isStackAbility } from '../../core/game/cards';
import { useSettings } from '../stores/settings';
import { cardBackOf } from '../ui/cardBack';
import { MATCH_SIZES, warmCards, warmCardsReady, warmImage, warmTokenChoices } from '../ui/imageCache';
import { landStylist, styledLand, type LandStyleOf } from '../ui/landStyles';
import { styledToken, type TokenArtOf, type TokenChoices } from '../ui/tokenArt';
import { resolvePredictedTokens } from './tokenWarm';

function refKey(card: CardImageRef): string {
  return `${card.expansionSetCode ?? card.setCode ?? ''}:${card.cardNumber ?? ''}:${card.imageFileName ?? ''}:${card.imageNumber ?? ''}:${card.name ?? ''}:${card.backFace || card.transformed ? 'b' : 'f'}`;
}

function applyPlayerStyles(
  card: CardView,
  landStyleOf?: LandStyleOf | null,
  tokenArtOf?: TokenArtOf | null,
): CardView {
  const stylist = landStyleOf ? landStylist(card) : undefined;
  const landed = stylist ? styledLand(card, landStyleOf!(stylist)) : card;
  const tokenPlayer = tokenArtOf ? landStylist(card) : undefined;
  return tokenPlayer ? styledToken(landed, tokenArtOf!(tokenPlayer)) : landed;
}

export interface InitialImagesOptions {
  tokenArtOf?: TokenArtOf | null;
  landStyleOf?: LandStyleOf | null;
}

export interface WarmImagesOptions extends InitialImagesOptions {
  playerTokenChoices?: readonly TokenChoices[];
}

/** Frame-0 cards whose art should be decoded immediately before revealing a newly opened match. */
export function criticalCardsIn(view: GameView): CardView[] {
  const cards: CardView[] = [...Object.values(view.myHand ?? {})];
  for (const item of Object.values(view.stack ?? {})) {
    if (!isStackAbility(item)) cards.push(item);
  }
  for (const player of view.players ?? []) {
    cards.push(
      ...Object.values(player.battlefield ?? {}),
      ...((player.commandList ?? []) as CardView[]),
    );
  }
  for (const zone of view.revealed ?? []) cards.push(...Object.values(zone.cards ?? {}));
  return cards.filter((card) => !isStackAbility(card) && !isModeBanner(card));
}

/**
 * Waits briefly (capped at `timeoutMs`) for the opening hand, commanders, and visible battlefield cards to decode
 * when a match first receives `GAME_INIT`, so frame 0 renders art instead of placeholders. Returns `true` immediately
 * when everything is already decoded (warm cache) or in test environments.
 */
export function useInitialImagesReady(
  view: GameView | null,
  timeoutMs = 1200,
  options?: InitialImagesOptions,
): boolean {
  const [ready, setReady] = useState(() => import.meta.env.MODE === 'test' || typeof Image === 'undefined');
  const latestView = useRef(view);
  const latestOptions = useRef(options);
  useEffect(() => {
    latestView.current = view;
    latestOptions.current = options;
  }, [view, options]);
  const hasView = !!view;

  useEffect(() => {
    if (ready || !hasView) return;
    const snapshot = latestView.current;
    if (!snapshot) return;
    const opts = latestOptions.current;
    const critical = criticalCardsIn(snapshot).map((card) => applyPlayerStyles(card, opts?.landStyleOf, opts?.tokenArtOf));
    let cancelled = false;
    void (critical.length === 0 ? Promise.resolve() : warmCardsReady(critical, ['normal'], timeoutMs)).then(() => {
      if (!cancelled) setReady(true);
    });
    return () => {
      cancelled = true;
    };
  }, [ready, hasView, timeoutMs]);

  return ready;
}

/** Every card the view shows or could show next (board, hands, piles, command zone, stack, reveals, and DFC backs). */
function cardsIn(view: GameView): CardView[] {
  const cards: CardView[] = [...Object.values(view.myHand ?? {})];
  for (const item of Object.values(view.stack ?? {})) {
    cards.push(item);
    const source = (item as CardView & { sourceCard?: CardView }).sourceCard;
    if (source) cards.push(source);
  }
  for (const player of view.players ?? []) {
    cards.push(
      ...Object.values(player.battlefield ?? {}),
      ...Object.values(player.graveyard ?? {}),
      ...Object.values(player.exile ?? {}),
      ...((player.commandList ?? []) as CardView[]),
    );
    if (player.topCard) cards.push(player.topCard);
  }
  for (const zone of view.exiles ?? []) cards.push(...Object.values(zone ?? {}));
  for (const zone of [...(view.revealed ?? []), ...(view.lookedAt ?? [])]) {
    cards.push(...Object.values(zone.cards ?? {}));
  }
  return cards;
}

function tryImageResolver() {
  try {
    return typeof imageResolver === 'function' ? imageResolver() : null;
  } catch {
    return null;
  }
}

/**
 * Keeps the pictures of every card in play downloaded and decoded at every size the match shows them (small board
 * cards and piles, normal, zoom, plus double-faced backs), ahead of decks warmed before the match, so hovering a card
 * or moving it between zones never waits on the network. New cards are warmed as they appear, and predicted tokens
 * from visible cards' rules text are warmed at low priority before those tokens hit the board.
 */
export function useWarmImages(view: GameView | null, options?: WarmImagesOptions) {
  const seen = useRef(new Set<string>());
  const seenPredicted = useRef(new Set<string>());
  const seenCustomTokens = useRef(new Set<string>());
  const pendingPredict = useRef<CardView[]>([]);
  const tokenArtOf = options?.tokenArtOf ?? null;
  const landStyleOf = options?.landStyleOf ?? null;
  const playerTokenChoices = options?.playerTokenChoices;
  const tokenArtOfRef = useRef(tokenArtOf);
  useEffect(() => {
    tokenArtOfRef.current = tokenArtOf;
  }, [tokenArtOf]);
  const paintedArt = useSettings((state) => state.settings.paintedArt);
  const back = useSettings((state) => state.settings.cardBack);

  useEffect(() => {
    const backArt = cardBackOf(null, { paintedArt, back });
    if (backArt) void warmImage(backArt, 'low');
  }, [paintedArt, back]);

  useEffect(() => {
    if (!playerTokenChoices || playerTokenChoices.length === 0) return;
    const fresh: TokenChoices = {};
    for (const choices of playerTokenChoices) {
      for (const [token, picture] of Object.entries(choices)) {
        const key = `${token}=${picture}`;
        if (seenCustomTokens.current.has(key)) continue;
        seenCustomTokens.current.add(key);
        fresh[token] = picture;
      }
    }
    if (Object.keys(fresh).length > 0) warmTokenChoices(fresh, 'low');
  }, [playerTokenChoices]);

  useEffect(() => {
    if (!view) return;
    const fresh: CardView[] = [];
    const toPredict: CardView[] = [];
    const consider = (raw: CardView) => {
      if (isStackAbility(raw) || isModeBanner(raw)) return;
      const styled = applyPlayerStyles(raw, landStyleOf, tokenArtOf);
      const key = refKey(styled);
      if (seen.current.has(key)) return;
      seen.current.add(key);
      fresh.push(styled);
      if (!seenPredicted.current.has(key)) {
        seenPredicted.current.add(key);
        toPredict.push(raw);
      }
    };
    for (const card of cardsIn(view)) {
      consider(card);
      if (card.secondCardFace) consider(card.secondCardFace);
    }
    if (fresh.length > 0) warmCards(fresh);

    if (toPredict.length === 0 && pendingPredict.current.length === 0) return;
    const resolver = tryImageResolver();
    if (!resolver) return;
    const queue = [...pendingPredict.current, ...toPredict];
    pendingPredict.current = [];
    const predicted: CardImageRef[] = [];
    let waitingLinks = false;
    for (const card of queue) {
      const owner = landStylist(card);
      const choices = owner && tokenArtOfRef.current ? tokenArtOfRef.current(owner) : undefined;
      const resolved = resolvePredictedTokens(card, choices, resolver);
      if (resolved === null) {
        pendingPredict.current.push(card);
        waitingLinks = true;
      } else {
        predicted.push(...resolved);
      }
    }
    if (predicted.length > 0) warmCards(predicted, MATCH_SIZES, 'low');
    if (!waitingLinks) return;

    const unsubscribe = resolver.subscribeKey(null, () => {
      if (!resolver.linksLoaded()) return;
      unsubscribe();
      const batch = pendingPredict.current;
      pendingPredict.current = [];
      const late: CardImageRef[] = [];
      for (const card of batch) {
        const owner = landStylist(card);
        const choices = owner && tokenArtOfRef.current ? tokenArtOfRef.current(owner) : undefined;
        const resolved = resolvePredictedTokens(card, choices, resolver);
        if (resolved) late.push(...resolved);
      }
      if (late.length > 0) warmCards(late, MATCH_SIZES, 'low');
    });
    return unsubscribe;
  }, [view, landStyleOf, tokenArtOf]);
}
