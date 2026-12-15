import type { GameView } from '../../protocol/generated/views';
import { myAttackers, myBlockers } from './interaction';
import type { Prompt } from './prompt';
import { actingPlayerId, controlledTurn } from './turnControl';

/**
 * Arena-style smart passing, decided on the client. The server asks for priority at every stop; when the player
 * has nothing real to do there, the client answers for them. "Real" means a spell to cast, a land to play or a
 * non-mana ability to activate: a land that can only tap for mana is not a reason to stop.
 */

/** Where the player wants priority in combat on one side's turn (the server always offers it there). */
export interface CombatStops {
  /** after attackers are declared */
  attackers: boolean;
  /** after blockers are declared */
  blockers: boolean;
}

export interface TurnCombatStops {
  yourTurn: CombatStops;
  opponentTurn: CombatStops;
}

/** True when the player asked to stop in this combat step: there are attackers, and the stop is set for this turn. */
export function combatStopHere(view: GameView | null | undefined, stops: TurnCombatStops | null | undefined): boolean {
  if (!view || !stops) return false;
  const step = view.step === 'DECLARE_ATTACKERS' ? 'attackers' : view.step === 'DECLARE_BLOCKERS' ? 'blockers' : null;
  if (!step) return false;
  if (!(view.combat ?? []).some((group) => Object.keys(group.attackers ?? {}).length > 0)) return false;
  // on a turn we control (Mindslaver), its player's decisions are ours: their turn plays as our own
  const acting = actingPlayerId(view);
  const myTurn = !!acting && view.activePlayerId === acting;
  return !!(myTurn ? stops.yourTurn : stops.opponentTurn)?.[step];
}

export interface AutoPassSettings {
  /** pass priority when nothing can be played */
  autoPass: boolean;
  /** answer "no attacks" / "no blocks" when no creature can attack or block */
  autoSkipCombat: boolean;
  /**
   * on the opponent's turn, permanents' activated abilities count as something to do (instants always do); off, they
   * still count while creatures attack or something is on the stack
   */
  abilitiesOnTheirTurn: boolean;
  /** Arena's full control: the client never answers for the player */
  fullControl?: boolean;
  /**
   * Arena's pass turn (the ">>" toggle, Shift+Enter): every priority this turn is passed, whatever is on the stack or
   * in hand, and on the player's own turn nobody attacks. Blocks and the choices an effect asks for still wait.
   */
  passTurn?: boolean;
  /** combat steps where the player wants to stop */
  combatStops?: TurnCombatStops;
  /**
   * the player's own stop at their beginning of combat; without it the client still gets that stop from the server
   * (core/game/stops) and keeps it only to crew a Vehicle or animate a permanent before attackers are declared
   */
  beginCombatStop?: boolean;
}

/**
 * A mana ability the server lists among "other" abilities (dual lands, "any color" sources): its text is only a
 * cost and "Add ...".
 */
function isManaText(text: string | undefined): boolean {
  return !!text && /^[^:]*:\s*Add\b[^.]*\.?$/i.test(text.replace(/<[^>]*>/g, '').trim());
}

/** Turning a face-down permanent up (morph, disguise, manifest, cloak): a special action, any time you have priority. */
function isTurnFaceUp(text: string | undefined): boolean {
  return /\bturn this face-down\b/i.test((text ?? '').replace(/<[^>]*>/g, ''));
}

/** Flash-granting abilities (Alchemist's Refuge, Emergence Zone, Winding Canyons): worth stopping for at an opponent's end step. */
function isFlashEnabler(text: string | undefined): boolean {
  return /\bas though (?:they|it) had flash\b/i.test((text ?? '').replace(/<[^>]*>/g, ''));
}

/** The player's face-down permanents (the server cuts ability text, so the text alone can miss a long cost). */
function myFaceDown(view: GameView): Set<string> {
  const acting = actingPlayerId(view);
  const mine = (view.players ?? []).find((player) => player.playerId === acting);
  return new Set(Object.entries(mine?.battlefield ?? {}).filter(([, permanent]) => permanent.faceDown).map(([id]) => id));
}

/**
 * Objects with something to do besides making mana; optionally only spells, land plays and turning face-down
 * permanents up (a morph flipped after blocks is as much a play as an instant).
 */
export function meaningfulPlays(view: GameView | null | undefined, includeAbilities = true): string[] {
  const objects = view?.canPlayObjects?.objects ?? {};
  const faceDown = view ? myFaceDown(view) : new Set<string>();
  const endStepWithHand = view?.step === 'END_TURN' && Object.keys(view.myHand ?? {}).length > 0;
  return Object.entries(objects)
    .filter(([id, stats]) => (stats.basicCastAbilities?.length ?? 0) + (stats.basicPlayAbilities?.length ?? 0)
      + (stats.other ?? []).filter((record) => !isManaText(record.value)
        && (includeAbilities || faceDown.has(id) || isTurnFaceUp(record.value) || (endStepWithHand && isFlashEnabler(record.value)))).length > 0)
    .map(([id]) => id);
}

/**
 * Crew, or "becomes a 3/3 ... creature" (manlands): abilities whose moment is before attackers are declared. The
 * server cuts ability text at 50 characters, which often leaves only the power and toughness.
 */
function enablesAttack(text: string | undefined): boolean {
  const plain = (text ?? '').replace(/<[^>]*>/g, '');
  return /^Crew\b/i.test(plain.trim()) || /\bbecomes?\b.*(\bcreature|\d+\/\d+)/i.test(plain);
}

/** Objects with an ability that turns something into an attacker right now (see enablesAttack). */
export function attackEnablers(view: GameView | null | undefined): string[] {
  const objects = view?.canPlayObjects?.objects ?? {};
  return Object.entries(objects)
    .filter(([, stats]) => (stats.other ?? []).some((record) => enablesAttack(record.value)))
    .map(([id]) => id);
}

/** Combat steps after attackers are declared: with nobody attacking there is nothing to respond to in them. */
const AFTER_ATTACKS = new Set(['DECLARE_ATTACKERS', 'DECLARE_BLOCKERS', 'FIRST_COMBAT_DAMAGE', 'COMBAT_DAMAGE', 'END_COMBAT']);

function noCombat(view: GameView): boolean {
  return AFTER_ATTACKS.has(view.step ?? '')
    && Object.keys(view.stack ?? {}).length === 0
    && !(view.combat ?? []).some((group) => Object.keys(group.attackers ?? {}).length > 0);
}

/**
 * The moments on the opponent's turn when a permanent's ability is a real answer even with abilitiesOnTheirTurn off:
 * creatures are attacking, or something is on the stack (Circle of Protection, a regenerator, a sacrifice outlet).
 */
function underThreat(view: GameView): boolean {
  return Object.keys(view.stack ?? {}).length > 0
    || (AFTER_ATTACKS.has(view.step ?? '') && (view.combat ?? []).some((group) => Object.keys(group.attackers ?? {}).length > 0));
}

export type AutoAnswer = 'pass' | 'noAttacks' | 'noBlocks';

/** What to answer for the player right now, or null when the decision is theirs. */
export function autoAnswer(view: GameView | null | undefined, prompt: Prompt | null, settings: AutoPassSettings): AutoAnswer | null {
  if (!view || !prompt) return null;
  if (settings.passTurn) {
    if (prompt.kind === 'priority') return 'pass';
    if (prompt.kind === 'declareAttackers' && myAttackers(view).length === 0) return 'noAttacks';
    return null;
  }
  if (settings.fullControl) return null;
  switch (prompt.kind) {
    case 'priority':
    {
      // Never auto-pass while piloting a controlled opponent's turn (Mindslaver, The Dominion Bracelet):
      // the player needs priority stops to inspect their hand and tap their lands.
      if (controlledTurn(view, prompt)?.acting) return null;
      const acting = actingPlayerId(view, prompt);
      const myTurn = !!acting && view.activePlayerId === acting;
      // a stop the player did not ask for (core/game/stops), auto-pass on or off: only a Vehicle to crew or a land
      // to animate keeps it
      if (myTurn && view.step === 'BEGIN_COMBAT' && !settings.beginCombatStop && Object.keys(view.stack ?? {}).length === 0) {
        return attackEnablers(view).length === 0 ? 'pass' : null;
      }
      if (!settings.autoPass) return null;
      if (combatStopHere(view, settings.combatStops)) return null;
      // like Arena: when no creature attacks, the rest of combat goes by even with instants in hand
      if (settings.autoSkipCombat && noCombat(view)) return 'pass';
      return meaningfulPlays(view, myTurn || settings.abilitiesOnTheirTurn || underThreat(view)).length === 0 ? 'pass' : null;
    }
    // the server stops listing creatures once they are declared: with everything chosen the list is empty too, and
    // that declaration is the player's to confirm
    case 'declareAttackers':
      return settings.autoSkipCombat && prompt.possibleAttackers.length === 0 && myAttackers(view).length === 0 ? 'noAttacks' : null;
    case 'declareBlockers':
      return settings.autoSkipCombat && prompt.possibleBlockers.length === 0 && myBlockers(view).length === 0 ? 'noBlocks' : null;
    default:
      return null;
  }
}
