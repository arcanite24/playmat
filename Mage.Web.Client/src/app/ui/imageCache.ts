import { imageResolver } from '../../core/images/useCardImage';
import { showsBackFace, type CardFace, type CardImageRef, type ImageSize } from '../../core/images/imageLinks';
import type { ResolvedCardStyle } from './cardTreatments/types';
import { pictureCard, type TokenChoices } from './tokenArt';
import { DEVICE_PICTURES, storePictures } from '../nativePictures';

/**
 * Card pictures already downloaded and decoded in this session. A card face whose picture is here shows it on its
 * first frame instead of flashing the text frame while the browser reports the load again.
 */
const decoded = new Set<string>();
const pending = new Map<string, Promise<void>>();
/**
 * LRU map of detached HTMLImageElement handles keeping decoded bitmaps alive in the browser's memory cache so moving
 * cards across zones, turning binder pages, or re-opening zooms never triggers a re-decode hitch.
 */
const held = new Map<string, HTMLImageElement>();
export const MAX_HELD = 1500;

/**
 * Warming waits its turn: at most this many pictures download at once, at low fetch priority, so a whole deck being
 * warmed never holds up the pictures the screen is showing right now (those load through their own <img>).
 */
export const MAX_WARMING = 8;
export type WarmPriority = 'high' | 'low';
interface Waiting {
  src: string;
  priority: WarmPriority;
  start: () => void;
}
const waiting: Waiting[] = [];
let active = 0;

/** pictures already asked of the browser's cache, so a card re-rendering doesn't ask again */
const probed = new Set<string>();

function hold(src: string, image: HTMLImageElement) {
  if (held.has(src)) held.delete(src);
  held.set(src, image);
  if (held.size > MAX_HELD) {
    const oldest = held.keys().next().value;
    if (oldest !== undefined) held.delete(oldest);
  }
}

function touchHeld(src: string) {
  const existing = held.get(src);
  if (!existing) return;
  held.delete(src);
  held.set(src, existing);
}

/**
 * Whether a picture can show on the first frame: decoded earlier this session, or ready in the browser's image cache
 * (an earlier visit, another tab). An image the browser has in memory reports `complete` as soon as its src is set;
 * one it doesn't is let go at once, so probing never downloads a picture the card face would load lazily.
 */
export function isDecoded(src: string): boolean {
  if (decoded.has(src)) {
    touchHeld(src);
    return true;
  }
  if (probed.has(src) || typeof Image === 'undefined') return false;
  probed.add(src);
  const image = new Image();
  image.src = src;
  if (image.complete && image.naturalWidth > 0) {
    decoded.add(src);
    hold(src, image);
    return true;
  }
  image.src = '';
  return false;
}

/**
 * Marks a URL as decoded in this session and pins a clean detached handle in the LRU map if the browser already has
 * it complete in memory (without retaining any React-rendered DOM node).
 */
export function markDecoded(src: string) {
  decoded.add(src);
  if (held.has(src)) {
    touchHeld(src);
    return;
  }
  if (typeof Image === 'undefined') return;
  const pin = new Image();
  pin.src = src;
  if (pin.complete && pin.naturalWidth > 0) {
    hold(src, pin);
  } else {
    pin.src = '';
  }
}

export interface DecodedCardMatch {
  /** Already-decoded URL ready to paint on frame 0 with zero flash. */
  src: string;
  /** True when this decoded image is at least as sharp as the requested size (no upgrade fetch needed). */
  sufficient: boolean;
}

const SUFFICIENT_SIZES: Record<ImageSize, readonly ImageSize[]> = {
  small: ['small', 'normal', 'large'],
  normal: ['normal', 'large'],
  large: ['large'],
  art_crop: ['art_crop'],
  png: ['png'],
};

const FALLBACK_SIZES: Record<ImageSize, readonly ImageSize[]> = {
  small: [],
  normal: ['small'],
  large: ['normal', 'small'],
  art_crop: [],
  png: [],
};

function tryImageResolver() {
  try {
    return typeof imageResolver === 'function' ? imageResolver() : null;
  } catch {
    return null;
  }
}

/**
 * Synchronous check for any already-decoded image of the same card and face:
 * - Equal or higher resolution (`sufficient: true`): use directly with zero network cost (e.g., hand `normal`
 *   satisfies battlefield `small` immediately and crisply).
 * - Lower resolution (`sufficient: false`): show immediately on frame 0 while the target size decodes in the
 *   background and swaps in seamlessly (e.g., binder `normal` fills hover `large` with zero blank frame).
 */
export function resolveDecodedFallback(
  card: CardImageRef | null | undefined,
  face: CardFace,
  size: ImageSize,
): DecodedCardMatch | null {
  if (!card) return null;
  const resolver = tryImageResolver();
  if (typeof resolver?.resolveIfCached !== 'function') return null;
  for (const candidate of SUFFICIENT_SIZES[size]) {
    const src = resolver.resolveIfCached(card, face, candidate);
    if (src && isDecoded(src)) return { src, sufficient: true };
  }
  for (const candidate of FALLBACK_SIZES[size]) {
    const src = resolver.resolveIfCached(card, face, candidate);
    if (src && isDecoded(src)) return { src, sufficient: false };
  }
  return null;
}

/**
 * Download and decode a picture ahead of time. High priority (cards in play) goes ahead of low priority (decks warmed
 * before a match), which only downloads while the browser has nothing better to do.
 */
export function warmImage(src: string, priority: WarmPriority = 'high'): Promise<void> {
  if (decoded.has(src)) {
    touchHeld(src);
    return Promise.resolve();
  }
  const existing = pending.get(src);
  if (existing) {
    if (priority === 'high') promote(src);
    return existing;
  }
  const done = new Promise<void>((resolve) => {
    const entry: Waiting = { src, priority, start: () => void load(src, priority).finally(resolve) };
    if (priority === 'high') waiting.splice(firstLow(), 0, entry);
    else waiting.push(entry);
  }).finally(() => pending.delete(src));
  pending.set(src, done);
  pump();
  return done;
}

/**
 * Downloads and decodes `src` off the main thread immediately (bypassing the background warm queue) so a visible card
 * upgrading from a lower-res placeholder or switching sizes swaps atomically with zero blank frame.
 */
export async function decodeImageNow(src: string, priority: 'high' | 'auto' = 'auto'): Promise<boolean> {
  if (isDecoded(src)) return true;
  if (typeof Image === 'undefined') return false;
  try {
    const image = new Image();
    image.decoding = 'async';
    if (priority === 'high') (image as HTMLImageElement & { fetchPriority?: string }).fetchPriority = 'high';
    image.src = src;
    if (typeof image.decode === 'function') {
      await image.decode();
    } else {
      await new Promise<void>((resolve, reject) => {
        image.onload = () => resolve();
        image.onerror = () => reject(new Error('load failed'));
      });
    }
    decoded.add(src);
    hold(src, image);
    return true;
  } catch {
    return false;
  }
}

function firstLow(): number {
  const index = waiting.findIndex((entry) => entry.priority === 'low');
  return index < 0 ? waiting.length : index;
}

/** A queued low-priority picture that the board now wants moves up with the other high-priority ones. */
function promote(src: string) {
  const index = waiting.findIndex((entry) => entry.src === src && entry.priority === 'low');
  if (index < 0) return;
  const [entry] = waiting.splice(index, 1);
  entry.priority = 'high';
  waiting.splice(firstLow(), 0, entry);
}

function pump() {
  while (active < MAX_WARMING && waiting.length > 0) {
    const entry = waiting.shift()!;
    active++;
    entry.start();
  }
}

async function load(src: string, priority: WarmPriority): Promise<void> {
  try {
    // the board may have shown it while it waited
    if (decoded.has(src)) return;
    const image = new Image();
    image.decoding = 'async';
    if (priority === 'low') (image as HTMLImageElement & { fetchPriority?: string }).fetchPriority = 'low';
    image.src = src;
    await image.decode();
    decoded.add(src);
    hold(src, image);
  } catch {
    // a picture that fails here is tried again by the card face that shows it
  } finally {
    active--;
    pump();
  }
}

/** Every size the app shows a card at: the device's picture store keeps them all (board, zoom, deck boxes). */
const STORED_SIZES: ImageSize[] = ['small', 'normal', 'large', 'art_crop'];

/**
 * The sizes a match warms ahead of time: `normal` first (hand, wide permanents, stack, AND satisfies `small` via
 * `resolveDecodedFallback` with zero extra fetch), then `large` for zoom and card detail.
 */
export const MATCH_SIZES: ImageSize[] = ['normal', 'large'];

/**
 * Warms all art and layer assets of an Atelier card style (base art, foreground pop-out, diorama planes, foil mask,
 * fx map) so hovering or inspecting a styled card has zero texture pop-in.
 */
export function warmStyleLayers(style: ResolvedCardStyle | null | undefined, priority: WarmPriority = 'low') {
  if (!style) return;
  const urls = [
    style.art,
    style.layers.fg,
    style.layers.bg,
    style.layers.mg,
    style.layers.frame,
    style.layers.vfx,
    style.layers.foilMask,
    style.layers.fx,
  ];
  for (const url of urls) {
    if (url) void warmImage(url, priority);
  }
}

/**
 * Warm every picture of these cards at the sizes the match shows (board and zoom). Links that are still being looked
 * up are warmed as soon as the resolver learns them. In the Android app every size is also stored on the device.
 * Each size is warmed for every card before the next size, so the board's pictures come before the zoom's.
 */
export function warmCards(cards: Iterable<CardImageRef>, sizes: ImageSize[] = MATCH_SIZES, priority: WarmPriority = 'high') {
  watchLinks(cards, sizes, (src) => void warmImage(src, priority));
}

/** A deck list entry, as stored (DeckCardInfo) or as sent to the server (WireDeck). */
interface DeckEntry {
  cardName?: string;
  setCode?: string | null;
  cardNumber?: string | null;
}

/** The cards of a deck (main deck and sideboard), as picture lookups. */
export function deckPictures(deck: { cards?: DeckEntry[]; sideboard?: DeckEntry[] } | null | undefined): CardImageRef[] {
  if (!deck) return [];
  return [...(deck.cards ?? []), ...(deck.sideboard ?? [])]
    .filter((card) => !!card.cardName)
    .map((card) => ({ name: card.cardName, setCode: card.setCode ?? undefined, cardNumber: card.cardNumber ?? undefined }));
}

/** Warm the pictures chosen in a player's token art settings (account or deck). */
export function warmTokenChoices(choices: TokenChoices | null | undefined, priority: WarmPriority = 'low') {
  if (!choices) return;
  const tokens: CardImageRef[] = [];
  for (const picture of Object.values(choices)) {
    const card = pictureCard(picture);
    if (card) tokens.push(card);
  }
  if (tokens.length > 0) warmCards(tokens, MATCH_SIZES, priority);
}

/**
 * Warm a deck that is about to be played (yours or a known opponent's) at the match's sizes, at low priority: it
 * downloads while the table is set up, and gives way to whatever the screen is showing.
 */
export function warmDeck(deck: (Parameters<typeof deckPictures>[0] & { tokenArt?: TokenChoices }) | null | undefined) {
  const cards = deckPictures(deck);
  if (cards.length > 0) warmCards(cards, MATCH_SIZES, 'low');
  warmTokenChoices(deck?.tokenArt, 'low');
}

/**
 * Resolves once all `cards` have their requested sizes decoded, OR once `timeoutMs` elapses (never blocking
 * indefinitely offline or when a CDN is slow). Resolves immediately when every card is already decoded or when
 * running without a real browser Image decoder.
 */
export function warmCardsReady(
  cards: Iterable<WarmableCard>,
  sizes: ImageSize[] = ['normal'],
  timeoutMs = 1200,
): Promise<void> {
  if (typeof Image === 'undefined') return Promise.resolve();
  const resolver = tryImageResolver();
  if (!resolver) return Promise.resolve();
  const unique: WarmableCard[] = [];
  const seenKeys = new Set<string>();
  for (const card of cards) {
    const key = dedupeKey(card);
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    unique.push(card);
  }
  if (unique.length === 0) return Promise.resolve();
  resolver.prefetch(unique);

  const pendingUrls = new Set<string>();
  let allResolved = true;
  for (const card of unique) {
    const faces: CardFace[] = card.transformable || card.secondCardFace
      ? ['front', 'back']
      : [showsBackFace(card) ? 'back' : 'front'];
    for (const face of faces) {
      for (const size of sizes) {
        const src = resolver.resolve(card, face, size);
        if (typeof src === 'string') {
          if (!isDecoded(src)) pendingUrls.add(src);
        } else if (src === null) {
          allResolved = false;
        }
      }
    }
  }
  if (allResolved && pendingUrls.size === 0) return Promise.resolve();

  return new Promise<void>((resolve) => {
    let settled = false;
    let unsubscribe: () => void = () => undefined;
    const timer = setTimeout(finish, timeoutMs);
    const inFlight = new Set<string>();
    const doneUrls = new Set<string>();

    function finish() {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      unsubscribe();
      resolve();
    }

    const pump = () => {
      if (settled) return;
      let complete = true;
      for (const card of unique) {
        const faces: CardFace[] = card.transformable || card.secondCardFace
          ? ['front', 'back']
          : [showsBackFace(card) ? 'back' : 'front'];
        for (const face of faces) {
          for (const size of sizes) {
            const src = resolver.resolve(card, face, size);
            if (src === null) {
              complete = false;
            } else if (typeof src === 'string' && !isDecoded(src) && !doneUrls.has(src)) {
              complete = false;
              if (!inFlight.has(src)) {
                inFlight.add(src);
                void warmImage(src, 'high').finally(() => {
                  doneUrls.add(src);
                  inFlight.delete(src);
                  pump();
                });
              }
            }
          }
        }
      }
      if (complete) finish();
    };

    unsubscribe = resolver.subscribe(pump);
    pump();
  });
}

/**
 * A deck the player is looking at, likely to be played next: its picture links are looked up now, so the match only
 * has to download them. The Android app also keeps the pictures on the device, without decoding them now.
 */
export function storeCards(cards: Iterable<CardImageRef>) {
  if (DEVICE_PICTURES) watchLinks(cards, [], () => undefined);
  else tryImageResolver()?.prefetch(cards);
}

type WarmableCard = CardImageRef & { transformable?: boolean; secondCardFace?: CardImageRef };

function dedupeKey(card: WarmableCard): string {
  return `${card.expansionSetCode ?? card.setCode ?? ''}:${card.cardNumber ?? ''}:${card.imageFileName ?? ''}:${card.imageNumber ?? ''}:${card.name ?? ''}:${showsBackFace(card) ? 'b' : 'f'}:${card.transformable ? 't' : ''}`;
}

/** Calls `onLink` with each card's link at each size as the resolver learns them; device storage rides along. */
function watchLinks(cards: Iterable<WarmableCard>, sizes: ImageSize[], onLink: (src: string) => void) {
  const resolver = tryImageResolver();
  if (!resolver) return;
  const unique: WarmableCard[] = [];
  const seenKeys = new Set<string>();
  for (const card of cards) {
    const key = dedupeKey(card);
    if (seenKeys.has(key)) continue;
    seenKeys.add(key);
    unique.push(card);
  }
  if (unique.length === 0) return;
  resolver.prefetch(unique);
  const remaining = new Set(unique);
  const wanted = DEVICE_PICTURES ? [...new Set([...sizes, ...STORED_SIZES])] : sizes;
  const tryWarm = () => {
    const store: string[] = [];
    const found: string[][] = sizes.map(() => []);
    for (const card of remaining) {
      let resolved = true;
      const faces: CardFace[] = card.transformable || card.secondCardFace
        ? ['front', 'back']
        : [showsBackFace(card) ? 'back' : 'front'];
      for (const face of faces) {
        // if normal or large is already decoded for this card+face, skip warming small (CardFace reuses the sharper bitmap)
        const normalAlreadyDecoded = typeof resolver.resolveIfCached === 'function'
          && (['normal', 'large'] as const).some((s) => {
            const url = resolver.resolveIfCached(card, face, s);
            return Boolean(url && decoded.has(url));
          });
        for (const size of wanted) {
          if (size === 'small' && normalAlreadyDecoded && !DEVICE_PICTURES) continue;
          const src = resolver.resolve(card, face, size);
          if (typeof src === 'string') {
            const index = sizes.indexOf(size);
            if (index >= 0) found[index].push(src);
            if (DEVICE_PICTURES) store.push(src);
          } else if (src === null) resolved = false;
        }
      }
      if (resolved) remaining.delete(card);
    }
    for (const links of found) links.forEach(onLink);
    storePictures(store);
    return remaining.size === 0;
  };
  if (tryWarm()) return;
  const unsubscribe = resolver.subscribe(() => {
    if (tryWarm()) unsubscribe();
  });
  // links that never resolve stop being watched after a while
  setTimeout(unsubscribe, 60_000);
}
