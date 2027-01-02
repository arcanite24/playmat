import { setCodeOf, type CardImageRef } from '../../core/images/imageLinks';
import type { ImageResolver } from '../../core/images/ImageResolver';
import type { CardView } from '../../protocol/generated/views';
import { pictureCard, type TokenChoices } from '../ui/tokenArt';

/**
 * Token prediction and lookup for match pre-warming. Kept in the lazy MatchStage chunk so the entry bundle
 * stays within budget.
 */

const CREATURE_TOKEN_RE = /\b[Cc]reates?\b[^.;]{0,80}?\b(?:\d+|\*|X)\/(?:\d+|\*|X)\s+(?:[a-z,]+\s+)*?([A-Z][A-Za-z'-]*(?:\s+[A-Z][A-Za-z'-]*){0,2})\s+(?:(?:artifact|enchantment|legendary|snow)\s+)*creature\s+tokens?\b/g;

const NAMED_TOKENS = [
  'Treasure', 'Food', 'Clue', 'Blood', 'Map', 'Powerstone', 'Junk', 'Shard', 'Gold', 'Incubator', 'Lander', 'Walker',
  'Monster Role', 'Royal Role', 'Sorcerer Role', 'Wicked Role', 'Young Hero Role', 'Cursed Role', 'Virtuous Role',
] as const;

const NAMED_TOKEN_RE = new RegExp(`\\b(${NAMED_TOKENS.join('|')})\\b`, 'gi');
const COPY_TOKEN_RE = /\btokens?\s+that(?:'s|\s+is|\s+are)\s+(?:a\s+)?cop(?:y|ies)\s+of\b/i;

const KEYWORD_TOKENS: readonly [RegExp, readonly string[]][] = [
  [/\binvestigate\b/i, ['Clue']],
  [/\bamass\s+orcs\b/i, ['Orc Army']],
  [/\bamass\s+zombies\b|\bamass\s+\d+\b/i, ['Zombie Army']],
  [/\bincubate\b/i, ['Incubator', 'Phyrexian']],
  [/\bliving\s+weapon\b/i, ['Phyrexian Germ', 'Germ']],
  [/\bfor\s+mirrodin\b/i, ['Rebel']],
  [/\bfabricate\b/i, ['Servo']],
  [/\bafterlife\b/i, ['Spirit']],
  [/\bmobilize\b/i, ['Warrior']],
  [/\bthe\s+monarch\b/i, ['XMAGE/The Monarch/1']],
  [/\b(?:daybound|nightbound|becomes\s+day|becomes\s+night)\b/i, ['XMAGE/Day/1', 'XMAGE/Night/1']],
  [/\b(?:morph|megamorph)\b/i, ['XMAGE/Morph/1']],
  [/\bmanifest\b/i, ['XMAGE/Manifest/1']],
  [/\bcloak\b/i, ['XMAGE/Cloak/1']],
  [/\bdisguise\b/i, ['XMAGE/Disguise/1']],
  [/\bforetell\b/i, ['XMAGE/Foretell/1']],
  [/\bascend\b|\bcity's\s+blessing\b/i, ["XMAGE/City's Blessing/1"]],
  [/\bthe\s+ring\s+tempts\s+you\b/i, ['XMAGE/The Ring/1']],
  [/\brad\s+counter/i, ['XMAGE/Radiation/1']],
];

const NAMED_LOOKUP = new Map<string, string>(NAMED_TOKENS.map((name) => [name.toLowerCase(), name]));

const stripHtml = (text: string) => text.replace(/<[^>]*>/g, ' ');

/**
 * Predicts token (and XMage overlay) names a card can create or put on the board from its rules text.
 */
export function predictTokenNames(card: Pick<CardView, 'name' | 'rules' | 'cardTypes'>): string[] {
  const rules = (card.rules ?? []).map(stripHtml).filter(Boolean);
  if (rules.length === 0) return [];

  const found: string[] = [];
  const seen = new Set<string>();
  const add = (name: string) => {
    const clean = name.trim();
    if (!clean || seen.has(clean)) return;
    seen.add(clean);
    found.push(clean);
  };

  for (const line of rules) {
    CREATURE_TOKEN_RE.lastIndex = 0;
    let match: RegExpExecArray | null;
    while ((match = CREATURE_TOKEN_RE.exec(line)) !== null) {
      add(match[1]);
    }

    if (/\b(?:token|create)/i.test(line)) {
      NAMED_TOKEN_RE.lastIndex = 0;
      while ((match = NAMED_TOKEN_RE.exec(line)) !== null) {
        const canonical = NAMED_LOOKUP.get(match[1].toLowerCase());
        if (canonical) add(canonical);
      }
    }

    if (COPY_TOKEN_RE.test(line)) add('XMAGE/Copy/1');

    for (const [pattern, names] of KEYWORD_TOKENS) {
      if (pattern.test(line)) names.forEach(add);
    }

    if (/\bemblem\b/i.test(line) && card.name) {
      const first = card.name.split(/[,\s]+/)[0]?.trim();
      if (first && first !== 'The') add(`Emblem ${first}`);
    }
  }

  return found;
}

/**
 * Resolves predicted token pictures for `card` using `choices` (custom token art) first, then all printings of
 * that token in the card's own set (matching Rust's `token_view` selection), then a bounded fallback.
 * Returns `null` while `/data/scryfall-links.json` has not loaded yet.
 */
export function resolvePredictedTokens(
  card: CardView,
  choices: TokenChoices | undefined,
  resolver: ImageResolver,
): CardImageRef[] | null {
  if (!resolver.linksLoaded()) return null;
  const names = predictTokenNames(card);
  if (names.length === 0) return [];

  const set = setCodeOf(card);
  const refs: CardImageRef[] = [];
  const seen = new Set<string>();
  const pushPic = (pic: string) => {
    if (seen.has(pic)) return;
    const ref = pictureCard(pic);
    if (!ref) return;
    seen.add(pic);
    refs.push(ref);
  };

  for (const name of names) {
    if (name.startsWith('XMAGE/')) {
      pushPic(name);
      continue;
    }

    const custom = choices?.[name];
    if (custom) {
      pushPic(custom);
      continue;
    }

    const inSet = resolver.tokenPicturesInSet(name, set);
    if (inSet && inSet.length > 0) {
      inSet.forEach(pushPic);
      continue;
    }

    const parts = name.split(/\s+/);
    if (parts.length > 1) {
      const last = parts[parts.length - 1];
      const lastCustom = choices?.[last];
      if (lastCustom) {
        pushPic(lastCustom);
        continue;
      }
      const lastInSet = resolver.tokenPicturesInSet(last, set);
      if (lastInSet && lastInSet.length > 0) {
        lastInSet.forEach(pushPic);
        continue;
      }
    }

    const fallback = resolver.tokenPictures(name);
    if (fallback && fallback.length > 0) {
      fallback.slice(0, 2).forEach(pushPic);
    } else if (parts.length > 1) {
      const lastFallback = resolver.tokenPictures(parts[parts.length - 1]);
      if (lastFallback && lastFallback.length > 0) {
        lastFallback.slice(0, 2).forEach(pushPic);
      }
    }
  }

  return refs;
}
