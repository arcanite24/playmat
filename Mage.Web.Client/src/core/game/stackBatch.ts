import type { CardView, GameView } from '../../protocol/generated/views';
import { isStackAbility } from './cards';
import { stripMarkup } from './prompt';

export const FAST_RESOLVE_THRESHOLD = 2;

export interface StackEffectRun {
  key: string;
  ids: string[];
  count: number;
}

export interface StackGroup {
  lead: CardView;
  items: CardView[];
  count: number;
}

function normalizeText(text: string | undefined): string {
  return stripMarkup(text ?? '').replace(/\s+/g, ' ').trim().toLowerCase();
}

/**
 * Fingerprint of a spell or ability on the stack by kind, controller, source/card name, and rules text.
 * Ignores object id, cardId, and targets so repeated copies burst together in VFX.
 */
export function stackEffectKey(card: CardView): string {
  const ability = isStackAbility(card);
  const source = ability ? (card as CardView & { sourceCard?: CardView }).sourceCard : undefined;
  const name = normalizeText(source?.name ?? card.displayName ?? card.name);
  const rules = (card.rules ?? []).map(normalizeText).filter(Boolean).join('|');
  return `${ability ? 'A' : 'S'}|${card.controllerId ?? ''}|${name}|${rules}`;
}

/** What a trigger that doesn't target is about ("whenever another creature enters, its controller..."), as the server lists it. */
const RELATED = /related objects: \[/;

/** Each permanent as a player tells it from others; none for one with attachments, which isn't like any other. */
export function permanentLooks(view: GameView | null | undefined): ReadonlyMap<string, string> {
  const looks = new Map<string, string>();
  for (const player of view?.players ?? []) {
    for (const [id, permanent] of Object.entries(player.battlefield ?? {})) {
      if ((permanent.attachments ?? []).length > 0) continue;
      const counters = (permanent.counters ?? []).map((counter) => `${counter.name}:${counter.count}`).join(',');
      looks.set(id, [player.playerId, permanent.name, permanent.isToken ? 'token' : '', permanent.power, permanent.toughness, permanent.damage ?? 0, permanent.tapped ? 'tapped' : '', counters].join('/'));
    }
  }
  return looks;
}

/**
 * Strict fingerprint including chosen targets, used for priority auto-passing and visual grouping. With `looks`, a
 * trigger nobody chose targets for is the same as one about another permanent that looks the same, as the server
 * counts them (`Game::target_looks`): a trigger for each of 100 tokens is 100 copies.
 */
export function stackStrictEffectKey(card: CardView, looks?: ReadonlyMap<string, string>): string {
  const targets = card.targets ?? [];
  const key = stackEffectKey(card);
  if (looks && targets.length > 0 && RELATED.test(key) && targets.every((id) => looks.has(id))) {
    return `${key.replace(/\|related objects: \[[^|]*/, '')}|t:${targets.map((id) => looks.get(id)).join(',')}`;
  }
  return `${key}|t:${targets.join(',')}`;
}

/** Contiguous run of matching items from the top of the stack (index 0 in `view.stack`). */
export function topSameEffectRun(view: GameView | null | undefined, strict = true): StackEffectRun | null {
  const items = Object.values(view?.stack ?? {});
  if (items.length === 0) return null;
  const looks = strict ? permanentLooks(view) : undefined;
  const keyOf = (card: CardView) => (strict ? stackStrictEffectKey(card, looks) : stackEffectKey(card));
  const key = keyOf(items[0]);
  const ids: string[] = [];
  for (const item of items) {
    if (keyOf(item) !== key) break;
    if (item.id) ids.push(item.id);
  }
  return ids.length > 0 ? { key, ids, count: ids.length } : null;
}

/** Counts how many items remaining on `nextStack` share an effect key with any item in `departed`. */
export function remainingSameEffectCount(departed: readonly CardView[], nextStack: readonly CardView[]): number {
  if (departed.length === 0 || nextStack.length === 0) return 0;
  const keys = new Set(departed.map(stackEffectKey));
  let count = 0;
  for (const item of nextStack) {
    if (keys.has(stackEffectKey(item))) count++;
  }
  return count;
}

/**
 * Groups contiguous stack items with the same strict effect key, keeping clickable or selected items ungrouped
 * so targeting a spell or ability on the stack always leaves every valid target individually clickable.
 */
export function groupStackItems(
  items: readonly CardView[],
  clickable: ReadonlySet<string>,
  selected: ReadonlySet<string>,
  looks?: ReadonlyMap<string, string>,
): StackGroup[] {
  const groups: StackGroup[] = [];
  let current: StackGroup | null = null;
  let currentKey = '';
  for (const item of items) {
    const id = item.id ?? '';
    const locked = !id || (!clickable.has(id) && !selected.has(id));
    const key = stackStrictEffectKey(item, looks);
    if (current && locked && currentKey === key && current.items.every((other) => {
      const oid = other.id ?? '';
      return !oid || (!clickable.has(oid) && !selected.has(oid));
    })) {
      current.items.push(item);
      current.count++;
    } else {
      current = { lead: item, items: [item], count: 1 };
      currentKey = key;
      groups.push(current);
    }
  }
  return groups;
}
