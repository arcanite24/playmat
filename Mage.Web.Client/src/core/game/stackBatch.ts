import type { CardView, GameView, PlayerView } from '../../protocol/generated/views';
import { isStackAbility } from './cards';
import { stripMarkup } from './prompt';

export const FAST_RESOLVE_THRESHOLD = 2;

export interface StackEffectRun {
  key: StackCopyKey;
  ids: string[];
  count: number;
}

export interface StackGroup {
  lead: CardView;
  items: CardView[];
  count: number;
}

export type StackPlayerPriorityState = 'priority' | 'passed' | 'waiting';

/**
 * Per-player priority/pass state exposed by the current protocol view.
 * Java PlayerView populates `passed*` flags and `hasPriority`; the Rust engine currently only sends live `hasPriority`
 * (all `passed*` flags are hardcoded false in playmat-engine/src/view.rs). Neither engine sends per-stack-item pass
 * history, so players who have not signalled a standing pass stay in `waiting` rather than faking a passed state.
 */
export function stackPriorityStates(players: readonly PlayerView[] | undefined): { id: string; name: string; state: StackPlayerPriorityState }[] {
  const living = (players ?? []).filter((player) => player.playerId && !player.hasLeft);
  if (living.length < 2) return [];
  return living.map((player) => {
    const passed = Boolean(
      player.passedUntilStackResolved
      || player.passedTurn
      || player.passedAllTurns
      || player.passedUntilEndOfTurn,
    );
    const state: StackPlayerPriorityState = player.hasPriority
      ? 'priority'
      : passed
        ? 'passed'
        : 'waiting';
    return { id: player.playerId!, name: player.name || 'Player', state };
  });
}

function normalizeText(text: string | undefined): string {
  return stripMarkup(text ?? '').replace(/\s+/g, ' ').trim().toLowerCase();
}

/** The line that lists what a trigger is about, by id. */
function isRelated(rule: string): boolean {
  return normalizeText(rule).startsWith('related objects: [');
}

/**
 * Fingerprint of a spell or ability on the stack by kind, controller, source/card name, and rules text.
 * Ignores object id, cardId, and targets so repeated copies burst together in VFX.
 */
export function stackEffectKey(card: CardView): string {
  const ability = isStackAbility(card);
  const source = ability ? (card as CardView & { sourceCard?: CardView }).sourceCard : undefined;
  const name = normalizeText(source?.name ?? card.displayName ?? card.name);
  // (what a trigger is about is listed by id, a target in all but name)
  const rules = (card.rules ?? []).filter((rule) => !isRelated(rule)).map(normalizeText).filter(Boolean).join('|');
  return `${ability ? 'A' : 'S'}|${card.controllerId ?? ''}|${name}|${rules}`;
}

/** A spell or ability on the stack as the server tells copies apart: what it does and what it's aimed at. */
export interface StackCopyKey {
  effect: string;
  targets: string;
  /** triggers about permanents that look the same have the same one (the host's `alikeKey`) */
  alike?: string;
}

export function stackCopyKey(card: CardView & { alikeKey?: string }): StackCopyKey {
  const related = (card.rules ?? []).filter(isRelated);
  return { effect: stackEffectKey(card), targets: [...(card.targets ?? []), ...related].join(','), alike: card.alikeKey };
}

/** Whether two are copies, for priority auto-passing and visual grouping: the same targets, or ones the server calls alike. */
export function isStackCopy(a: StackCopyKey, b: StackCopyKey): boolean {
  return a.effect === b.effect && (a.targets === b.targets || (!!a.alike && a.alike === b.alike));
}

/** Whether a run's next copy is no longer like the one the player passed: its permanent has changed since. */
export function stoppedBeingAlike(passed: StackCopyKey, next: CardView): boolean {
  const key = stackCopyKey(next);
  return key.targets !== passed.targets && key.alike !== passed.alike;
}

/** Contiguous run of matching items from the top of the stack (index 0 in `view.stack`). */
export function topSameEffectRun(view: GameView | null | undefined, strict = true): StackEffectRun | null {
  const items = Object.values(view?.stack ?? {});
  if (items.length === 0) return null;
  const key = stackCopyKey(items[0]);
  const ids: string[] = [];
  for (const item of items) {
    const other = stackCopyKey(item);
    if (strict ? !isStackCopy(key, other) : key.effect !== other.effect) break;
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
 * Groups contiguous stack items that are copies of one, keeping clickable or selected items ungrouped
 * so targeting a spell or ability on the stack always leaves every valid target individually clickable.
 */
export function groupStackItems(
  items: readonly CardView[],
  clickable: ReadonlySet<string>,
  selected: ReadonlySet<string>,
): StackGroup[] {
  const groups: StackGroup[] = [];
  let current: StackGroup | null = null;
  let currentKey: StackCopyKey | null = null;
  for (const item of items) {
    const id = item.id ?? '';
    const locked = !id || (!clickable.has(id) && !selected.has(id));
    const key = stackCopyKey(item);
    if (current && currentKey && locked && isStackCopy(currentKey, key) && current.items.every((other) => {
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
