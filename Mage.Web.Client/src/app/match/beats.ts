import type { CombatGroupView, GameView } from '../../protocol/generated/views';
import { MAX_HOLD_MS, type Stage } from '../../core/game/pacing';
import { stackEffectKey } from '../../core/game/stackBatch';
import type { Primitive } from './cardVfx';
import type { LifeStep } from './combatDamageLayout';

export type { LifeStep };

/**
 * The timeline of each game view the table draws, so everything that view changes happens in order. Vfx.tsx plays a
 * view's effects on their own timings (a swing connecting, a bolt arriving, a card's flight putting it down) and notes
 * here when they happen:
 *
 * - the game cues (useGameCues.ts) sound on the first hit and on the landings;
 * - each player's life total (PlayerPlate.tsx) changes when the hit or the lifelink reaching them lands;
 * - the next view, and the result screen after the final board, wait until the view's blocking playback is over
 *   (`settle`): the pacing (core/game/pacing.ts) asks `tablePlayback` for it.
 *
 * What blocks is a policy (see BLOCKING below): the moments a player has to see to follow the game. Flights and
 * effects that only fade out don't hold the game up.
 */

/** a plain bolt of noncombat damage flying to what it hits */
export const BOLT_MS = 480;
/** shortened bolt flight when fast-resolving a burst of identical stack effects */
export const FAST_BOLT_MS = 110;
/** shortened post-hit pause during a fast-resolve burst */
export const FAST_AFTER_HIT_MS = 25;

/** when each signature effect reaches what it hits (SignatureVfx.tsx); the rest hit as they start */
const SIGNATURE_IMPACT: Partial<Record<Primitive, number>> = { lightning: 60, fire: 420, counter: 420, tendrils: 450, claws: 120 };

export function signatureImpact(fx: Primitive): number {
  return SIGNATURE_IMPACT[fx] ?? 0;
}

/**
 * The blocking policy: how long after each moment the next view waits.
 * - a hit (a swing connecting, a bolt or signature effect arriving): its splash and recoil read before anything moves on
 * - the end of each swing: the creature back in its place
 * - a player brought to 0 or less: the lethal moment holds, so the result screen comes after it
 * Not blocking: cards flying between zones, damage numbers floating away, dissolves, rings, counters, beams.
 */
export const BLOCKING = { afterHit: 220, afterSwing: 0, afterLethal: 1300 } as const;

export interface ViewBeats {
  /** when the view's first hit lands (ms after it arrives) */
  impact: number;
  /** when the cards it puts onto the battlefield land */
  land: number;
  /** when its blocking playback is over: the next view may follow (BLOCKING) */
  settle: number;
  /** when each player's or creature's change shows: hit, or healed by lifelink motes reaching them */
  changes?: ReadonlyMap<string, number>;
  /** step-by-step timed life deltas for players hit or healed several times in one update */
  lifeSteps?: ReadonlyMap<string, readonly LifeStep[]>;
}

interface Noted extends ViewBeats {
  /** when it was noted (performance.now()) */
  at: number;
}

const NONE: ViewBeats = { impact: 0, land: 0, settle: 0 };
const beats = new WeakMap<GameView, Noted>();
const waiting = new WeakMap<GameView, Set<() => void>>();
/** when each object's latest change shows (performance.now() time), from the latest view noted */
const changes = new Map<string, number>();
/** timed life steps per player (performance.now() timestamps), from the latest view noted */
const timedSteps = new Map<string, { at: number; delta: number }[]>();

const now = () => (typeof performance !== 'undefined' ? performance.now() : Date.now());

export function noteBeats(view: GameView, value: ViewBeats) {
  const at = now();
  beats.set(view, { ...value, at });
  // the changes already shown are forgotten
  for (const [id, when] of changes) if (when <= at) changes.delete(id);
  for (const [id, ms] of value.changes ?? []) changes.set(id, at + ms);
  for (const [id, steps] of timedSteps) {
    if (steps.length === 0 || steps[steps.length - 1].at <= at) timedSteps.delete(id);
  }
  for (const [id, steps] of value.lifeSteps ?? []) {
    if (steps.length >= 2) {
      timedSteps.set(id, steps.map((step) => ({ at: at + step.at, delta: step.delta })));
    } else {
      timedSteps.delete(id);
    }
  }
  const waiters = waiting.get(view);
  waiting.delete(view);
  waiters?.forEach((wake) => wake());
}

/** The beats of a drawn view; none (play at once) for a view drawn without motion. */
export function beatsOf(view: GameView | null | undefined): ViewBeats {
  return (view && beats.get(view)) ?? NONE;
}

/** How long until the latest change noted for this player or creature shows (0: it already has, or none is due). */
export function changeIn(id: string | null | undefined): number {
  const at = id ? changes.get(id) : undefined;
  return at === undefined ? 0 : Math.max(0, at - now());
}

/** Remaining timed life steps for this player (empty when none are pending). */
export function lifeStepsIn(id: string | null | undefined): readonly LifeStep[] {
  const steps = id ? timedSteps.get(id) : undefined;
  if (!steps || steps.length === 0) return [];
  const current = now();
  return steps.map((step) => ({ at: Math.max(0, step.at - current), delta: step.delta }));
}

/** Vfx notes a view within a frame or two of it being shown; a view it never notes (not drawn) doesn't wait long. */
const NOTE_WAIT_MS = 250;
/** when the player explicitly slows AI actions, let multi-AI turns queue far more steps before catching up */
const AI_PACE_BACKLOG = 64;

function combatIds(combat: CombatGroupView[] | undefined, role: 'attackers' | 'blockers'): Set<string> {
  const ids = new Set<string>();
  for (const group of combat ?? []) {
    for (const id of Object.keys(group[role] ?? {})) ids.add(id);
  }
  return ids;
}

/**
 * Whether `next` shows an AI action that a player following the table wants time to read: an AI putting a spell or
 * ability onto the stack, an AI spell or ability resolving off the stack, or an AI declaring attackers or blockers.
 * Mana taps, untaps, draws and empty step changes return false so pacing stays focused on real plays.
 */
export function isAiActionBeat(previous: GameView, next: GameView): boolean {
  const aiIds = new Set(
    (next.players ?? [])
      .filter((player) => player.isHuman === false && player.playerId)
      .map((player) => player.playerId!),
  );
  if (aiIds.size === 0) return false;

  const prevStack = previous.stack ?? {};
  const nextStack = next.stack ?? {};
  for (const [id, item] of Object.entries(nextStack)) {
    if (!(id in prevStack) && item.controllerId && aiIds.has(item.controllerId)) return true;
  }
  for (const [id, item] of Object.entries(prevStack)) {
    if (!(id in nextStack) && item.controllerId && aiIds.has(item.controllerId)) return true;
  }

  for (const role of ['attackers', 'blockers'] as const) {
    const prevCombat = combatIds(previous.combat, role);
    for (const group of next.combat ?? []) {
      for (const [id, card] of Object.entries(group[role] ?? {})) {
        if (!prevCombat.has(id) && card.controllerId && aiIds.has(card.controllerId)) return true;
      }
    }
  }
  return false;
}

/** default pause for unreactable stack actions (counterspells, board wipes, instant resolutions) */
export const UNREACTABLE_HOLD_MS = 1000;

const UNREACTABLE_TEXT_RE = /\bcounter target\b|\bdestroy all\b|\bexile all\b|\bsacrifice all\b|\breturn all\b|\bdeals?\s+\d+\s+damage to each\b/i;

function isRepeatedStackResolution(previous: GameView, next: GameView, controllerIds?: ReadonlySet<string>): boolean {
  const prevStack = previous.stack ?? {};
  const nextStack = next.stack ?? {};
  const nextItems = Object.values(nextStack);
  if (nextItems.length === 0) return false;
  const nextKeys = new Set(nextItems.map(stackEffectKey));
  return Object.entries(prevStack).some(([id, item]) => (
    !(id in nextStack)
    && (!controllerIds || Boolean(item.controllerId && controllerIds.has(item.controllerId)))
    && nextKeys.has(stackEffectKey(item))
  ));
}

function isRepeatedAiStackResolution(previous: GameView, next: GameView): boolean {
  const aiIds = new Set(
    (next.players ?? [])
      .filter((player) => player.isHuman === false && player.playerId)
      .map((player) => player.playerId!),
  );
  return aiIds.size > 0 && isRepeatedStackResolution(previous, next, aiIds);
}

function battlefieldCount(view: GameView): number {
  let count = 0;
  for (const player of view.players ?? []) count += Object.keys(player.battlefield ?? {}).length;
  return count;
}

function matchesUnreactableCard(card: NonNullable<GameView['stack']>[string]): boolean {
  return UNREACTABLE_TEXT_RE.test((card.rules ?? []).join(' '));
}

/**
 * Whether `next` shows a notable unreactable stack action (a counterspell, board wipe, or instant/sorcery resolving
 * without the local player holding priority) that warrants a brief ~1s hold so the player can read what happened.
 * Repeated copies of the same effect skip this hold when `fastResolveStack` is on so bursts stay responsive.
 */
export function isUnreactableStackBeat(previous: GameView, next: GameView, fastResolveStack = true): boolean {
  const prevStack = previous.stack ?? {};
  const nextStack = next.stack ?? {};
  const iHavePriority = Boolean((next.players ?? []).find((player) => player.playerId === next.myPlayerId)?.hasPriority);

  const removedIds = Object.keys(prevStack).filter((id) => !(id in nextStack));
  if (removedIds.length > 0) {
    if (fastResolveStack && isRepeatedStackResolution(previous, next)) return false;
    if (removedIds.length >= 2) return true;
    const removed = prevStack[removedIds[0]];
    if (removed && matchesUnreactableCard(removed)) return true;
    if (battlefieldCount(previous) - battlefieldCount(next) >= 2) return true;
  }

  if (!iHavePriority) {
    for (const [id, item] of Object.entries(nextStack)) {
      if (!(id in prevStack) && matchesUnreactableCard(item)) return true;
    }
  }
  return false;
}

/**
 * Creates a playback stage for the table (pacing.ts): each view waits for its noted blocking VFX, when
 * `aiDelayMs > 0` holds AI spells, resolutions and combat declarations for at least `aiDelayMs`, and when
 * `holdUnreactableStack` is on holds unreactable counterspell/board-wipe beats briefly so players can read them.
 * With `fastResolveStack`, repeated resolutions of the same AI effect cap the delay to 120ms.
 */
export function createTablePlayback(options: { aiDelayMs?: number; fastResolveStack?: boolean; holdUnreactableStack?: boolean } = {}): Stage {
  const aiDelayMs = Math.max(0, options.aiDelayMs ?? 0);
  const fastResolveStack = Boolean(options.fastResolveStack);
  const holdUnreactableStack = Boolean(options.holdUnreactableStack);
  let previous: GameView | null = null;
  const stage: Stage = {
    present(view, ready) {
      let holdMs = 0;
      if (previous) {
        if (aiDelayMs > 0 && isAiActionBeat(previous, view)) {
          holdMs = fastResolveStack && isRepeatedAiStackResolution(previous, view)
            ? Math.min(aiDelayMs, 120)
            : aiDelayMs;
        }
        if (holdUnreactableStack && isUnreactableStackBeat(previous, view, fastResolveStack)) {
          holdMs = Math.max(holdMs, UNREACTABLE_HOLD_MS);
        }
      }
      previous = view;
      // a hidden page draws nothing (and its timers are throttled): it keeps up with the game
      if (typeof document !== 'undefined' && document.hidden) {
        ready();
        return () => undefined;
      }
      const presentedAt = now();
      let timer: ReturnType<typeof setTimeout> | null = null;
      const wake = () => {
        const current = now();
        const noted = beats.get(view);
        const vfxLeft = noted ? noted.settle - (current - noted.at) : 0;
        const beatLeft = holdMs > 0 ? holdMs - (current - presentedAt) : 0;
        const left = Math.max(vfxLeft, beatLeft);
        if (timer) clearTimeout(timer);
        timer = null;
        if (left <= 0) ready();
        else timer = setTimeout(ready, left);
      };
      if (beats.has(view)) {
        wake();
      } else {
        const waiters = waiting.get(view) ?? new Set();
        waiters.add(wake);
        waiting.set(view, waiters);
        timer = setTimeout(() => {
          waiters.delete(wake);
          wake();
        }, NOTE_WAIT_MS);
      }
      return () => {
        if (timer) clearTimeout(timer);
        waiting.get(view)?.delete(wake);
      };
    },
  };
  if (aiDelayMs > 0) {
    stage.maxHoldMs = Math.max(MAX_HOLD_MS, aiDelayMs + 2000);
    stage.backlog = AI_PACE_BACKLOG;
  } else if (holdUnreactableStack) {
    stage.maxHoldMs = Math.max(MAX_HOLD_MS, UNREACTABLE_HOLD_MS + 2000);
  }
  return stage;
}

/** The table as the pacing sees it (pacing.ts): each view is ready once its noted blocking playback is over. */
export const tablePlayback: Stage = createTablePlayback();
