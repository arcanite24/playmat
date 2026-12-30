import { useEffect } from 'react';
import { autoAnswer, type AutoAnswer } from '../../core/game/autoPass';
import type { Command } from '../../core/game/interaction';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';
import { FAST_RESOLVE_THRESHOLD, topSameEffectRun } from '../../core/game/stackBatch';
import { useSettings } from '../stores/settings';

/** Long enough to see what changed on the board, short enough not to feel like waiting. */
const BEAT_MS = 280;
/** Passing the turn: quick, but each step still reads on the phase ladder as it goes by. */
const PASS_TURN_BEAT_MS = 120;
/** Passing repeated identical copies of the top-of-stack effect. */
const FAST_STACK_BEAT_MS = 25;

const COMMANDS: Record<AutoAnswer, Command> = {
  pass: { type: 'boolean', value: false },
  // confirming the declaration with nothing chosen
  noAttacks: { type: 'boolean', value: true },
  noBlocks: { type: 'boolean', value: true },
};

/**
 * Answers for the player when they have nothing to decide (see core/game/autoPass): passing priority with nothing
 * to play, declaring no attacks or blocks when nothing can. Holding priority turns it off. Returns what it is about
 * to answer, so the decision corner can say so. passTurn (Arena's ">>") passes everything this turn, holding or not.
 * fastBatchPass passes the remaining copies of a contiguous identical top-of-stack run after the player passed once.
 */
export function useAutoPass(
  session: GameSession,
  state: GameSessionState,
  enabled: boolean,
  passTurn = false,
  fastBatchPass = false,
): AutoAnswer | null {
  const autoPass = useSettings((store) => store.settings.autoPass);
  const autoSkipCombat = useSettings((store) => store.settings.autoSkipCombat);
  const abilitiesOnTheirTurn = useSettings((store) => store.settings.abilitiesOnTheirTurn);
  const fastResolveStack = useSettings((store) => store.settings.fastResolveStack);
  const combatStops = useSettings((store) => store.settings.combatStops);
  const beginCombatStop = useSettings((store) => !!store.settings.stops.yourTurn?.beforeCombat);
  const fullControl = useSettings((store) => store.fullControl);
  const canAnswer = state.mode === 'play' && !state.awaitingServer && !state.gameOver;
  const answer = canAnswer && fastBatchPass && enabled && !fullControl && state.prompt?.kind === 'priority'
    ? 'pass'
    : (enabled || passTurn) && canAnswer
      ? autoAnswer(state.view, state.prompt, { autoPass, autoSkipCombat, abilitiesOnTheirTurn, fullControl, passTurn, combatStops, beginCombatStop })
      : null;
  const fastStack = fastBatchPass || (
    fastResolveStack && answer === 'pass' && (topSameEffectRun(state.view, false)?.count ?? 0) >= FAST_RESOLVE_THRESHOLD
  );

  useEffect(() => {
    if (!answer) return;
    const timer = setTimeout(() => {
      void session.respond(COMMANDS[answer]).catch(() => undefined);
    }, fastStack ? FAST_STACK_BEAT_MS : passTurn ? PASS_TURN_BEAT_MS : BEAT_MS);
    return () => clearTimeout(timer);
  }, [answer, fastStack, passTurn, session, state.prompt]);

  return answer;
}
