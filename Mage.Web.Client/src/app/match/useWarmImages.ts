import { useEffect, useRef, useState } from 'react';
import type { CardImageRef } from '../../core/images/imageLinks';
import type { CardView, GameView } from '../../protocol/generated/views';
import { isStackAbility } from '../../core/game/cards';
import { useSettings } from '../stores/settings';
import { cardBackOf } from '../ui/cardBack';
import { warmCards, warmCardsReady, warmImage } from '../ui/imageCache';

function refKey(card: CardImageRef): string {
  return `${card.expansionSetCode ?? card.setCode ?? ''}:${card.cardNumber ?? ''}:${card.name ?? ''}:${card.backFace || card.transformed ? 'b' : 'f'}`;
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
  return cards.filter((card) => !isStackAbility(card));
}

/**
 * Waits briefly (capped at `timeoutMs`) for the opening hand, commanders, and visible battlefield cards to decode
 * when a match first receives `GAME_INIT`, so frame 0 renders art instead of placeholders. Returns `true` immediately
 * when everything is already decoded (warm cache) or in test environments.
 */
export function useInitialImagesReady(view: GameView | null, timeoutMs = 1200): boolean {
  const [ready, setReady] = useState(() => import.meta.env.MODE === 'test' || typeof Image === 'undefined');
  const latestView = useRef(view);
  useEffect(() => {
    latestView.current = view;
  }, [view]);
  const hasView = !!view;

  useEffect(() => {
    if (ready || !hasView) return;
    const snapshot = latestView.current;
    if (!snapshot) return;
    const critical = criticalCardsIn(snapshot);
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

/**
 * Keeps the pictures of every card in play downloaded and decoded at every size the match shows them (small board
 * cards and piles, normal, zoom, plus double-faced backs), ahead of decks warmed before the match, so hovering a card
 * or moving it between zones never waits on the network. New cards are warmed as they appear.
 */
export function useWarmImages(view: GameView | null) {
  const seen = useRef(new Set<string>());
  const paintedArt = useSettings((state) => state.settings.paintedArt);
  const back = useSettings((state) => state.settings.cardBack);

  useEffect(() => {
    const backArt = cardBackOf(null, { paintedArt, back });
    if (backArt) void warmImage(backArt, 'low');
  }, [paintedArt, back]);

  useEffect(() => {
    if (!view) return;
    const fresh: CardView[] = [];
    const consider = (card: CardView) => {
      if (isStackAbility(card)) return;
      const key = refKey(card);
      if (seen.current.has(key)) return;
      seen.current.add(key);
      fresh.push(card);
    };
    for (const card of cardsIn(view)) {
      consider(card);
      if (card.secondCardFace) consider(card.secondCardFace);
    }
    if (fresh.length > 0) warmCards(fresh);
  }, [view]);
}
