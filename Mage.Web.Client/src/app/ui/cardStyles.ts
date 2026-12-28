import { createContext, useContext } from 'react';
import { create } from 'zustand';
import type { CardArt } from '../../protocol/generated/views';
import { useLooks } from '../support/supportData';
import { cardArtUrl, useMyCardArt, type CardArtByName } from '../stores/cardArt';
import { useSession } from '../stores/session';
import { useSettings } from '../stores/settings';
import { catalogItem, useCosmetics } from './cosmeticsCatalog';
import {
  finishOf,
  isFramedTreatment,
  layerUrlsOf,
  treatmentOf,
  type ResolvedCardStyle,
} from './cardTreatments/types';

/**
 * Card styles (M30 + Atelier treatments): custom card art pulled from the capsule machines (career/capsules).
 * Existing wave 1-5 styles default to frameless full-art with a matte paper finish; framed treatments (M15, Extended,
 * Borderless, Retro, Showcase, 3D Pop-Out, Layered Diorama) bake crisp vector frames onto the card so the slim HUD
 * overlay stays hidden. Holding Alt (or the detail view's Printed switch) always shows the printed card.
 *
 * A picture the player uploaded for the card (stores/cardArt.ts) comes before a style from the machines, and follows
 * the same settings.
 */

export type CardStyleSetting = 'all' | 'mine' | 'off';

/** The styles a card's player wears, by card name: given by the match, null everywhere else. */
export type CardStylesOf = (playerId: string) => Record<string, string> | undefined;

/** Optional surface finish overrides per player, by card name. */
export type CardStyleFinishesOf = (playerId: string) => Record<string, string> | undefined;

export const CardStyleContext = createContext<CardStylesOf | null>(null);
export const CardStyleFinishesContext = createContext<CardStyleFinishesOf | null>(null);

/** A player's uploaded pictures, by card name: given by the match, null everywhere else. */
export type CardArtOf = (playerId: string) => CardArtByName | undefined;
export const CardArtContext = createContext<CardArtOf | null>(null);

/** How an uploaded picture is drawn: just the artwork gets the name, cost and type over it; a finished card has its own. */
export function customCardStyle(url: string, fullCard: boolean): ResolvedCardStyle {
  return { item: `custom:${url}`, art: url, treatment: 'full-art', finish: 'matte', framed: fullCard, custom: true, layers: layerUrlsOf(url) };
}

// one object per picture, so a redraw doesn't look like a new style
const customStyles = new WeakMap<CardArt, { url: string; style: ResolvedCardStyle }>();
function styleOfUpload(art: CardArt, serverUrl: string): ResolvedCardStyle {
  const url = cardArtUrl(art.picture!, serverUrl);
  const known = customStyles.get(art);
  if (known?.url === url) return known.style;
  const style = customCardStyle(url, art.fullCard === true);
  customStyles.set(art, { url, style });
  return style;
}

/** A card name as its picture's file is named: "Commander's Sphere" is commanders-sphere. */
export function cardSlug(name: string): string {
  return name.toLowerCase().replace(/['’]/g, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
}

/** A style's painting: a style id is "<capsule set>-<card slug>", its picture cardstyle/<set>/<slug>.webp. */
export function cardStyleArt(item: string, card: string): string | undefined {
  const slug = cardSlug(card);
  if (!item.endsWith(`-${slug}`)) return undefined;
  return `/career-art/cardstyle/${item.slice(0, item.length - slug.length - 1)}/${slug}.webp`;
}

/** Resolve a card style item id into its art URL, layout treatment, surface finish (default matte), and layers. */
export function resolveCardStyle(
  item: string,
  card: string,
  finishOverride?: string | null,
): ResolvedCardStyle | undefined {
  const art = cardStyleArt(item, card);
  if (!art) return undefined;
  const entry = catalogItem('cardstyle', item);
  const treatment = treatmentOf(entry?.treatment);
  const finish = finishOf(finishOverride ?? entry?.finish);
  return {
    item,
    art,
    treatment,
    finish,
    frameVariant: entry?.frameVariant,
    framed: isFramedTreatment(treatment),
    layers: layerUrlsOf(art, entry?.layers),
  };
}

/** Holding Alt shows every card as printed. */
export const usePeek = create<{ on: boolean }>(() => ({ on: false }));
if (typeof window !== 'undefined') {
  const set = (on: boolean) => {
    if (usePeek.getState().on !== on) usePeek.setState({ on });
  };
  window.addEventListener('keydown', (event) => {
    if (event.key === 'Alt') set(true);
  });
  window.addEventListener('keyup', (event) => {
    if (event.key === 'Alt') set(false);
  });
  window.addEventListener('blur', () => set(false));
}

/** The styles this account wears, from its own look as the server kept it. */
export function useMyCardStyles(): Record<string, string> | undefined {
  const me = useSession((state) => state.userName.toLowerCase());
  return useLooks((state) => state.looks[me]?.cardStyles ?? undefined);
}

/** Optional finish overrides this account wears per card name. */
export function useMyCardStyleFinishes(): Record<string, string> | undefined {
  const me = useSession((state) => state.userName.toLowerCase());
  return useLooks((state) => state.looks[me]?.cardStyleFinishes ?? undefined);
}

type StylableFace = { name?: string; isToken?: boolean; faceDown?: boolean; ownerId?: string; controllerId?: string };

/**
 * Full resolved treatment for a card, or undefined for the printed card: none for a token, a face-down card,
 * with painted art or card styles off, or while peeking with Alt.
 */
export function useResolvedCardStyle(card: StylableFace | undefined, printed = false): ResolvedCardStyle | undefined {
  const stylesOf = useContext(CardStyleContext);
  const finishesOf = useContext(CardStyleFinishesContext);
  const artOf = useContext(CardArtContext);
  const mine = useMyCardStyles();
  const myArt = useMyCardArt();
  const serverUrl = useSession((state) => state.serverUrl);
  const myFinishes = useMyCardStyleFinishes();
  // Subscribe to catalog updates so treatment/finish metadata resolves once the catalog loads.
  useCosmetics((state) => state.byKey);
  const setting = useSettings((state) => (state.settings.paintedArt ? state.settings.cardStyles : 'off'));
  const peeking = usePeek((state) => state.on);
  if (!card?.name || printed || peeking || setting === 'off' || card.isToken || card.faceDown) return undefined;
  const player = card.ownerId ?? card.controllerId;
  const uploads = artOf ? (player ? artOf(player) : undefined) : myArt;
  // own keys only: a card's name could be anything
  if (uploads && Object.hasOwn(uploads, card.name)) return styleOfUpload(uploads[card.name], serverUrl);
  const styles = stylesOf ? (player ? stylesOf(player) : undefined) : mine;
  const finishes = finishesOf ? (player ? finishesOf(player) : undefined) : myFinishes;
  const item = styles?.[card.name];
  return item ? resolveCardStyle(item, card.name, finishes?.[card.name]) : undefined;
}

/**
 * The painting URL a card is drawn as, or undefined for the printed card.
 */
export function useCardStyle(card: StylableFace | undefined, printed = false): string | undefined {
  return useResolvedCardStyle(card, printed)?.art;
}
