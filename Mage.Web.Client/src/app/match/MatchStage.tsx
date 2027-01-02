import { Menu } from 'lucide-react';
import { Fragment, lazy, memo, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import type { GameSession, GameSessionState } from '../../core/game/gameSession';
import type { Command } from '../../core/game/interaction';
import {
  commanderDamageTo,
  commandersByPlayer,
  NO_COMMANDER_DAMAGE_MEMORY,
  rememberCommanderDamage,
  type CommanderDamageMemory,
  type CommanderStatus,
} from '../../core/game/commander';
import { askedAttacker, defenderChoice, inRange } from '../../core/game/multiplayer';
import { playerDungeon } from '../../core/game/dungeon';
import { keepDefenders } from '../../core/game/combatStrikes';
import { confirmsTarget, withPickedTarget } from '../../core/game/confirmTarget';
import { parsePayment } from '../../core/game/payment';
import { xLimit } from '../../core/game/announceX';
import { applyHandOrder, reorderHandIds, sortHand } from '../../core/game/handOrder';
import { askedAboutCards } from '../../core/game/reveals';
import { revealedHandKeySet, revealedInHand } from '../../core/game/revealedHand';
import { delayLabel, isBroadcastDelay } from '../../core/game/broadcastDelay';
import { spectatorHand } from '../../core/game/spectatorHand';
import { controlledTurn } from '../../core/game/turnControl';
import { matchProgress } from '../../core/game/matchProgress';
import { pregameChoice } from '../../core/game/pregame';
import { mixedOffBoardTargets, offBoardTargets } from '../../core/game/offBoardTargets';
import { NO_OFF_ZONE_HOLD, nextOffZoneHold, offZonePlayables, type OffZoneHold } from '../../core/game/offZonePlayables';
import { predict, withPredictedAttack, withPrediction } from '../../core/game/prediction';
import type { CardView, ChatMessage, GameView, PlayerAction, PlayerLook, PlayerView } from '../../protocol/generated/views';
import { rosterOf, sleeveFor, SLEEVE_COLORS, useDecks } from '../stores/decks';
import { EngineBadge } from './EngineBadge';
import { engineOf } from './engine';
import { useT } from '../i18n';
import { useEvents } from '../stores/events';
import { useGames } from '../stores/games';
import { usePlay } from '../stores/play';
import { clampAiActionDelay, clampStackScale, useAutomation, useSettings } from '../stores/settings';
import { useManaPaymentSettings } from './useManaPaymentSettings';
import { progressionShown } from '../career/progressionEvents';
import { notify } from '../stores/toasts';
import { blockWarning } from '../../core/game/blockRequirements';
import { Button } from '../ui/Button';
import { CardFace } from '../ui/CardFace';
import { Dialog } from '../ui/Dialog';
import { MatPrint } from './MatPrint';
import { SettingsDialog } from '../screens/SettingsDialog';
import { useShellUi } from '../stores/shellUi';
import { KeyboardShortcuts } from './KeyboardShortcuts';
import { Stitch } from '../ui/Stitch';
import { ActionCluster } from './ActionCluster';
import { AttackGroups } from './AttackGroups';
import { PlaneBanner } from './PlaneBanner';
import { SchemeBanner } from './SchemeBanner';
import { DieRollBanner } from './DieRollBanner';
import { ActiveAutoAnswers, AlwaysAnswerMenu, TriggerOrderOptions } from './AutoAnswer';
import { BetweenGames } from './BetweenGames';
import { Arrows } from './Arrows';
import { attackerTargetNames, combatArrows, defenderColorMap, stackLeads } from './attackArrows';
import { buildBoard, cardKey, fitRow, type PermanentGroup, type PlayerBoard } from './boardModel';
import { CardDetail } from './CardDetail';
import { Coach } from './Coach';
import { LessonCoach } from './LessonCoach';
import { CardZoom } from './CardZoom';
import { CombatAttackersBar } from './CombatAttackersBar';
import { CombatPreview } from './CombatPreview';
import { DamageAssigner } from './DamageAssigner';
import { damageCorner, useDamageSplit } from './useDamageSplit';
import { EmoteBubbles } from './EmoteBubbles';
import { EmoteButton } from './emotes/EmoteButton';
import { useOpponentVoice } from './useOpponentVoice';
import { useRevealedHands } from './useRevealedHands';
import { setCardMotion, useFlipOrigin } from './flip';
import { GameLog } from './GameLog';
import { useMatchZoomKeys } from './matchZoomKeys';
import { Hand } from './Hand';
import './matchMessages';
import { useMatchUi } from './matchUi';
import { isTriggerOrderPrompt } from '../../core/game/autoAnswer';
import { isProliferate, proliferateMyTargets } from '../../core/game/autoChoice';
import { promptSourceId } from '../../core/game/promptSource';
import { abilityChooserSource } from '../../core/game/prompt';
import { useGameCues } from './useGameCues';
import { useInitialImagesReady, useWarmImages } from './useWarmImages';
import { useAutoCrew } from './useAutoCrew';
import { useAutoDamage } from './useAutoDamage';
import { useAutoTargetPlayer, usePickIdentical, useSkipSingleChoice, useSmartPreselect } from './useAutoChoices';
import { useAttackTarget } from './useAttackTarget';
import { useAttackGroups } from './useAttackGroups';
import { defaultDefender } from '../../core/game/attackTarget';
import { useAutoPay } from './useAutoPay';
import { useBatchTarget } from './useBatchTarget';
import { useAutoPass } from './useAutoPass';
import { FAST_RESOLVE_THRESHOLD, stoppedBeingAlike, topSameEffectRun, type StackCopyKey } from '../../core/game/stackBatch';
import { useBlockDrag } from './useBlockDrag';
import { useAutoOrder } from './useAutoOrder';
import { useBatchOrder } from './useBatchOrder';
import { Vfx } from './Vfx';
import { CommanderCastOverlay } from './CommanderCastOverlay';
import { createTablePlayback } from './beats';
import { CardOrderPicker } from './CardOrderPicker';
import { CardPicker, ChoicePanel, DungeonViewer, GameOverOverlay, MulliganOverlay, StartingPlayerOverlay, ZoneViewer } from './Overlays';
import { PermanentStack } from './PermanentStack';
import { clothOf, clothStyle } from './playmats';
import { arrowTints, landStyleKey, lookCloth, pairsOf, sparkColorOf, stampOf, theirClothBox } from './touches';
import { CardStyleContext, CardStyleFinishesContext } from '../ui/cardStyles';
import { TableLightScope } from '../ui/cardTreatments/TableLightScope';
import { LandStyleContext } from '../ui/landStyles';
import { mergeChoices, TokenArtContext, type TokenChoices } from '../ui/tokenArt';
import { useTokenArt } from '../stores/tokenArt';
import { useCosmetics } from '../ui/cosmeticsCatalog';
import { usePlayerLooks } from '../support/supportData';
import { opponentSleeve, playerSleeve } from '../support/supportModel';
import { PracticeTools } from './PracticeTools';
import { isEditableEventTarget } from '../ui/keys';
import { matchKeysBlocked } from './keyboard';
import { QuestTracker } from './QuestTracker';
import { AdviceDialog } from './AdviceDialog';
import { GameReview } from '../review/GameReview';
import { WhatIfDialog } from '../solo/WhatIfDialog';
import { refreshAssists, saveAndLeave, tryTurnAgain, useSoloAssists } from '../solo/soloData';
import { PhaseLadder } from './PhaseLadder';
import { DefenderPicker } from './DefenderPicker';
import { MiniPiles, Piles } from './Piles';
import { PlayerPlate } from './PlayerPlate';
import { PetSpot } from '../pets/PetSpot';
import { SpectatorBar, WatcherCount } from './SpectatorBar';
import { useWatchers } from './useWatchers';
import { Reveals } from './Reveals';
import { useReveals } from './useReveals';
import { StackZone } from './StackZone';
import { Stage } from './Stage';
import { useRightEdge } from './useRightEdge';
import { matchLayout, type MatchLayout, type RowsPlacement } from './matchLayout';
import styles from './MatchStage.module.css';

// what a counted game paid, on the game-over screen (B277); loads only when a game ends
const RewardsBeat = lazy(() => import('../career/RewardsBeat'));

const EMPTY: ReadonlySet<string> = new Set();
const ignore = () => undefined;
const NO_CARDS: readonly CardView[] = [];
const NO_COMMANDERS: readonly CommanderStatus[] = [];
/** stage pixels between your seat and the hand's fan */
const HAND_SEAT_GAP = 24;
/** wide: the quick-emote button beside your seat (48 and its gap); the hand keeps clear of it too */
const EMOTE_BUTTON_ROOM = 58;

/**
 * The view's combat groups, with attackers still aimed at the planeswalker or battle they attacked once it has left
 * the battlefield (the Rust host names its player then; see keepDefenders).
 */
function useKeptDefenders(view: GameView | null | undefined): GameView['combat'] {
  const [kept, setKept] = useState<{ view: GameView | null | undefined; combat: GameView['combat'] }>({ view, combat: view?.combat });
  if (kept.view !== view) {
    const players = new Set((view?.players ?? []).map((player) => player.playerId!));
    const present = new Set((view?.players ?? []).flatMap((player) => Object.keys(player.battlefield ?? {})));
    const combat = keepDefenders(view?.combat, kept.combat, players, present);
    setKept({ view, combat });
    return combat;
  }
  return kept.combat;
}

/** The deck being played's token art (ui/tokenArt.ts), over the account's. */
function useMyTokenArt(): TokenChoices | undefined {
  const deckId = usePlay((state) => state.deckId);
  const saved = useDecks((state) => state.saved);
  const account = useTokenArt((state) => state.choices);
  return useMemo(() => mergeChoices(account, saved.find((deck) => deck.id === deckId)?.tokenArt), [account, saved, deckId]);
}

function useSleeves() {
  const deckId = usePlay((state) => state.deckId);
  const sleeves = useDecks((state) => state.sleeves);
  const saved = useDecks((state) => state.saved);
  const starters = useDecks((state) => state.starters);
  return useMemo(() => {
    const deck = rosterOf({ saved, starters }).find((candidate) => candidate.id === deckId);
    const mine = sleeveFor(sleeves, deck);
    return { mine, cover: deck?.cover ?? null };
  }, [deckId, sleeves, saved, starters]);
}

export interface MatchStageProps {
  session: GameSession;
  state: GameSessionState;
  /** replays: the game log as it stood at the moment shown (the stage doesn't join a chat) */
  replayLog?: ChatMessage[];
  /** where leaving goes, instead of closing the game and going back to Play */
  onLeave?: () => void;
}

export function MatchStage({ session, state, replayLog, onLeave }: MatchStageProps) {
  const { view, playerId, mode, awaitingServer, prediction } = state;
  // a target tapped but not confirmed yet, for the question it answers
  const [picked, setPicked] = useState<{ prompt: unknown; id: string } | null>(null);
  const pickedId = picked && picked.prompt === state.interaction.prompt ? picked.id : null;
  const interaction = useMemo(
    () => (pickedId ? withPickedTarget(state.interaction, view, pickedId) : state.interaction),
    [state.interaction, view, pickedId],
  );
  const revealedHands = useRevealedHands(view, mode !== 'replay');
  const reveals = useReveals(view, mode !== 'replay');
  const t = useT();
  const navigate = useNavigate();
  const animations = useSettings((settings) => settings.settings.animations);
  const autoDismissReveals = useSettings((settings) => settings.settings.autoDismissReveals);
  const autoPay = useSettings((settings) => settings.settings.autoPayMana);
  const automation = useAutomation();
  useManaPaymentSettings(session, mode === 'play' && !!playerId && !!view);
  // watching and replays: the broadcast options
  const spectating = mode !== 'play';
  const broadcastDelay = useSettings((settings) => settings.settings.broadcastDelay);
  const hideHands = useSettings((settings) => settings.settings.hideHands);
  const largeZoom = useSettings((settings) => settings.settings.largeZoom);
  const bigZoom = useSettings((settings) => settings.settings.bigZoom);
  const matchSize = useSettings((settings) => settings.settings.matchSize);
  const aiActionDelay = useSettings((settings) => settings.settings.aiActionDelay);
  const fastResolveStack = useSettings((settings) => settings.settings.fastResolveStack);
  const holdUnreactableStack = useSettings((settings) => settings.settings.holdUnreactableStack);
  const stackScale = useSettings((settings) => settings.settings.stackScale);
  // the browser's zoom keys and a trackpad pinch step the match size: zoom alone cancels out (#147)
  useMatchZoomKeys(true);
  useEffect(() => {
    // the session only delays a game being watched; turning the delay off catches up at once
    session.setBroadcastDelay(mode === 'watch' && isBroadcastDelay(broadcastDelay) ? broadcastDelay * 1000 : 0);
  }, [session, mode, broadcastDelay]);
  useEffect(() => {
    // while the table is drawn, the server's views are shown at its pace: each waits for the last one's swings and
    // hits, AI spell pacing when set, unreactable action holds when on, and the result for the final board (beats.ts). Replays step through frames of their own.
    if (mode === 'replay') return;
    session.setStage(createTablePlayback({ aiDelayMs: clampAiActionDelay(aiActionDelay) * 1000, fastResolveStack, holdUnreactableStack }));
    return () => session.setStage(null);
  }, [session, mode, aiActionDelay, fastResolveStack, holdUnreactableStack]);
  const viewer = useMatchUi((ui) => ui.viewer);
  const openViewer = useMatchUi((ui) => ui.openViewer);
  const deckSleeves = useSleeves();
  const catalog = useCosmetics((cosmetics) => cosmetics.byKey);
  const [holding, setHolding] = useState(false);
  const fullControl = useSettings((settings) => settings.fullControl);
  const setFullControl = useSettings((settings) => settings.setFullControl);
  // full control lasts for the match on screen, as on Arena
  useEffect(() => () => useSettings.getState().setFullControl(false), []);
  // Arena's pass turn (">>"): set for one turn of one game, so it ends by itself when the next turn begins
  const [passTurnAt, setPassTurnAt] = useState<{ gameId: string; turn: number } | null>(null);
  const passTurn = !!passTurnAt && passTurnAt.gameId === state.gameId && passTurnAt.turn === (view?.turn ?? 0) && !state.gameOver;
  // Server-side skip actions (F4/F5/F9/F10): tracked so pressing again, Full Control, F3, or clicking Cancel clears them.
  const [skipAt, setSkipAt] = useState<{ gameId: string; action: PlayerAction; turn: number; stackSize: number } | null>(null);
  // Client-side fallback for fast batch resolution of contiguous identical effects on top of the stack.
  const [fastRun, setFastRun] = useState<{ gameId: string; key: StackCopyKey; remainingIds: ReadonlySet<string>; lastStackSize: number } | null>(null);
  const stackSize = Object.keys(view?.stack ?? {}).length;
  const activeSkip: PlayerAction | null = (() => {
    if (!skipAt || skipAt.gameId !== state.gameId || state.gameOver) return null;
    const currentTurn = view?.turn ?? 0;
    if (skipAt.action === 'PASS_PRIORITY_UNTIL_STACK_RESOLVED' && (stackSize === 0 || (stackSize > skipAt.stackSize && interaction.mode === 'priority'))) return null;
    if ((skipAt.action === 'PASS_PRIORITY_UNTIL_NEXT_TURN' || skipAt.action === 'PASS_PRIORITY_UNTIL_TURN_END_STEP') && currentTurn !== skipAt.turn) return null;
    if (skipAt.action === 'PASS_PRIORITY_UNTIL_TURN_END_STEP' && view?.step === 'END_TURN' && interaction.mode === 'priority') return null;
    if (skipAt.action === 'PASS_PRIORITY_UNTIL_MY_NEXT_TURN' && view?.activePlayerId === view?.myPlayerId && currentTurn > skipAt.turn) return null;
    return skipAt.action;
  })();
  const onCancelSkip = useCallback(() => {
    setSkipAt(null);
    setPassTurnAt(null);
    setFastRun(null);
    void session.respond({ type: 'action', action: 'PASS_PRIORITY_CANCEL_ALL_ACTIONS' }).catch(() => undefined);
  }, [session]);
  const onPassTurn = useCallback((on: boolean) => {
    if (!on) {
      setPassTurnAt(null);
      setSkipAt((current) => {
        if (current) void session.respond({ type: 'action', action: 'PASS_PRIORITY_CANCEL_ALL_ACTIONS' }).catch(() => undefined);
        return null;
      });
      return;
    }
    setPassTurnAt({ gameId: state.gameId, turn: session.getState().view?.turn ?? 0 });
    // passing the turn is the opposite of full control: Arena drops it
    useSettings.getState().setFullControl(false);
  }, [session, state.gameId]);
  const onFullControl = useCallback((on: boolean) => {
    if (on) {
      setPassTurnAt(null);
      setSkipAt(null);
      setFastRun(null);
      // Full control also cancels any active server-side skip (such as F9).
      void session.respond({ type: 'action', action: 'PASS_PRIORITY_CANCEL_ALL_ACTIONS' }).catch(() => undefined);
    }
    setFullControl(on);
  }, [session, setFullControl]);

  useEffect(() => setCardMotion(animations), [animations]);
  // a new game starts with a clean table
  useEffect(() => () => useMatchUi.setState({ zoom: null, dragging: null, viewer: null, logOpen: false, logScope: 'all', detail: null, sourceHover: null, promptSource: null, hoveredDefender: null, hoveredStackId: null, dieRoll: null, activeScheme: null }), []);

  // while mapping blockers, unstack front-row creature tokens (or fan large stacks wider) so every blocker/attacker is easy to click or drag (#599)
  const mappingBlockers = interaction.mode === 'declareBlockers'
    || (interaction.mode === 'target' && /attacker to block/i.test(interaction.prompt?.text ?? ''));
  // a click's likely outcome (a land tapped for mana) shows at once; the server's next view replaces it
  const board = useMemo(
    () => buildBoard(withPrediction(view, prediction), playerId, { unstackCombat: mappingBlockers }),
    [view, prediction, playerId, mappingBlockers],
  );
  // the dungeons players venture into: the "which room next" panel reads mine, the dungeon pile opens anyone's
  const myDungeon = useMemo(() => playerDungeon(board.me?.player), [board.me?.player]);
  const dungeonOf = useMatchUi((ui) => ui.dungeonOf);
  const openDungeon = useMatchUi((ui) => ui.openDungeon);
  const shownDungeonPlayer = dungeonOf ? board.players.get(dungeonOf) ?? null : null;
  const shownDungeon = useMemo(() => playerDungeon(shownDungeonPlayer), [shownDungeonPlayer]);
  // combat damage is split on the creatures themselves: clicking one adds a point of damage to it
  const damageSplit = useDamageSplit(interaction, view);
  const clickable = useMemo(
    () => new Set(damageSplit ? damageSplit.assignment.recipients.map((recipient) => recipient.id) : interaction.clickable.keys()),
    [interaction.clickable, damageSplit],
  );
  // an attacker keeps pointing at the planeswalker or battle it attacked after that left the battlefield (#413)
  const combat = useKeptDefenders(view);
  const combatNow = useMemo(() => combatArrows(combat), [combat]);
  const { blocking, attacks } = combatNow;
  const defenderColors = useMemo(() => defenderColorMap(view, playerId), [view, playerId]);
  const attackTargetNames = useMemo(() => attackerTargetNames(combat, view), [combat, view]);
  const leads = useMemo(() => stackLeads([board.me, ...board.opponents]), [board.me, board.opponents]);
  // a creature declared as an attacker steps forward before the server confirms it
  const attacking = useMemo(() => withPredictedAttack(combatNow.attacking, prediction), [combatNow.attacking, prediction]);
  const chosen = useMemo(() => withPredictedAttack(interaction.selected, prediction), [interaction.selected, prediction]);
  const pending = prediction?.id ?? null;
  const sortedHand = useSettings((settings) => settings.settings.sortHand);
  // a turn we control (Mindslaver, Emrakul, The Dominion Bracelet): show their hand throughout their turn and let the player switch views
  const control = useMemo(() => (mode === 'play' ? controlledTurn(view, interaction.prompt) : null), [mode, view, interaction.prompt]);
  const acting = control?.acting ? control : null;
  const [handOverride, setHandOverride] = useState<{ targetId: string; mode: 'mine' | 'controlled' } | null>(null);
  const activeHandOverride = control && handOverride && handOverride.targetId === control.player.playerId ? handOverride.mode : null;
  const myPlayerName = board.me?.player.name;
  const defaultShowControlled = !!control && (
    !!acting
    || (view?.activePlayerId === control.player.playerId && view?.priorityPlayerName !== myPlayerName)
  );
  const showingControlledHand = !!control && (
    activeHandOverride === 'controlled' ? true : activeHandOverride === 'mine' ? false : defaultShowControlled
  );
  const onSwitchHand = useCallback(() => {
    if (!control?.player.playerId) return;
    setHandOverride({ targetId: control.player.playerId, mode: showingControlledHand ? 'mine' : 'controlled' });
  }, [control?.player.playerId, showingControlledHand]);
  const actingBoard = useMemo(
    () => (acting ? board.opponents.find((one) => one.player.playerId === acting.player.playerId) ?? null : board.me?.isMe ? board.me : null),
    [acting, board.opponents, board.me],
  );
  const [handOrder, setHandOrder] = useState<readonly string[]>([]);
  const [lastSortedHand, setLastSortedHand] = useState(sortedHand);
  if (sortedHand !== lastSortedHand) {
    setLastSortedHand(sortedHand);
    if (sortedHand && handOrder.length > 0) setHandOrder([]);
  }
  const hand = useMemo(() => {
    const cards = showingControlledHand && control ? control.hand : Object.values(view?.myHand ?? {});
    const base = sortedHand ? sortHand(cards) : cards;
    return showingControlledHand ? base : applyHandOrder(base, handOrder);
  }, [showingControlledHand, control, view?.myHand, sortedHand, handOrder]);
  const onReorderHand = useCallback(
    (fromIndex: number, toIndex: number) => {
      if (showingControlledHand) return;
      const ids = hand.map((card) => card.id!).filter(Boolean);
      setHandOrder(reorderHandIds(ids, fromIndex, toIndex));
    },
    [showingControlledHand, hand],
  );
  // cards played from exile or a graveyard (an adventurer, flashback) join the hand while they can be played
  const liveOffZone = useMemo(() => (interaction.mode === 'priority' ? offZonePlayables(view, clickable) : null), [interaction.mode, view, clickable]);
  const [lastOffZone, setLastOffZone] = useState<OffZoneHold>(NO_OFF_ZONE_HOLD);
  const offZoneHold = useMemo(() => nextOffZoneHold(lastOffZone, liveOffZone, view), [lastOffZone, liveOffZone, view]);
  if (offZoneHold !== lastOffZone) setLastOffZone(offZoneHold);
  const offZone = useMemo(() => offZonePlayables(view, offZoneHold.ids), [view, offZoneHold]);
  const handAndPlayables = useMemo(() => (offZone.length > 0 ? [...hand, ...offZone.map((entry) => entry.card)] : hand), [hand, offZone]);
  const fromZone = useMemo(() => new Map(offZone.map((entry) => [entry.card.id!, entry.zone])), [offZone]);
  const offZoneInHand = useMemo(() => new Set(offZone.map((entry) => cardKey(entry.card))), [offZone]);
  const myRevealedKeys = useMemo(
    () => revealedHandKeySet(revealedHands, showingControlledHand && control ? control.player.playerId : board.me?.player.playerId),
    [revealedHands, showingControlledHand, control, board.me?.player.playerId],
  );
  // watching: the seat's hand, if its player lets us see it, and only backs while hands are hidden for the broadcast
  // (a replay of one's own game shows the hand that was held, as before)
  const seatHand = useMemo(
    () => (spectating ? spectatorHand(view, board.me?.player, mode === 'watch' && hideHands) : null),
    [spectating, mode, view, board.me?.player, hideHands],
  );
  const stack = useMemo(() => Object.values(view?.stack ?? {}), [view?.stack]);
  const topStrictRun = useMemo(
    () => (stack.length >= FAST_RESOLVE_THRESHOLD ? topSameEffectRun(view, true) : null),
    [view, stack.length],
  );
  const fastRunValid = Boolean(
    fastRun
    && fastRun.gameId === state.gameId
    && !state.gameOver
    && fastResolveStack
    && !fullControl
    && !holding
    && stackSize > 0
    && stackSize <= fastRun.lastStackSize
    && stack[0]?.id
    && fastRun.remainingIds.has(stack[0].id)
    // (the server asks again when the next one isn't like the one passed any more)
    && !stoppedBeingAlike(fastRun.key, stack[0]),
  );
  if (fastRun && !fastRunValid) {
    setFastRun(null);
  } else if (fastRun && fastRunValid && stackSize < fastRun.lastStackSize) {
    setFastRun({ ...fastRun, lastStackSize: stackSize });
  }
  const fastBatchPass = fastRunValid && interaction.mode === 'priority';

  // the declare-blockers prompt whose blocks were warned about, and why (a second press sends them anyway)
  const [blockWarned, setBlockWarned] = useState<{ prompt: unknown; text: string } | null>(null);
  const onCommand = useCallback((command: Command) => {
    // Cancel on a payment is never dropped: auto-pay keeps a tap with the server most of the time
    if (command.type === 'boolean' && !command.value && session.getState().interaction.mode === 'payMana') {
      session.cancelPayment();
      return;
    }
    // one answer per question: while the server works on the last one, further answers are dropped
    if (command.type !== 'action' && session.getState().awaitingServer) return;
    // blocks that leave a "must be blocked if able" attacker unblocked are not sent on the first press
    const current = session.getState();
    const asked = current.interaction.prompt;
    if (command.type === 'boolean' && command.value && current.interaction.mode === 'declareBlockers'
      && asked?.kind === 'declareBlockers' && blockWarned?.prompt !== asked) {
      const unblocked = blockWarning(current.view, asked);
      if (unblocked) {
        setBlockWarned({ prompt: asked, text: t('match.block.mustBeBlocked', { name: unblocked.name || t('match.block.anAttacker') }) });
        return;
      }
    }
    if (command.type === 'action' && (command.action === 'HOLD_PRIORITY' || command.action === 'UNHOLD_PRIORITY')) {
      setHolding(command.action === 'HOLD_PRIORITY');
      if (command.action === 'HOLD_PRIORITY') setFastRun(null);
    }
    if (command.type === 'boolean' && !command.value && current.interaction.mode === 'priority' && fastResolveStack && !fullControl && !holding) {
      const run = topSameEffectRun(current.view, true);
      if (run && run.count >= FAST_RESOLVE_THRESHOLD) {
        setFastRun({
          gameId: state.gameId,
          key: run.key,
          remainingIds: new Set(run.ids),
          lastStackSize: Object.keys(current.view?.stack ?? {}).length,
        });
      }
    }
    if (command.type === 'action') {
      if (command.action === 'PASS_PRIORITY_CANCEL_ALL_ACTIONS') {
        setSkipAt(null);
        setFastRun(null);
      } else if (
        command.action === 'PASS_PRIORITY_UNTIL_MY_NEXT_TURN'
        || command.action === 'PASS_PRIORITY_UNTIL_NEXT_TURN'
        || command.action === 'PASS_PRIORITY_UNTIL_TURN_END_STEP'
        || command.action === 'PASS_PRIORITY_UNTIL_STACK_RESOLVED'
      ) {
        setSkipAt({
          gameId: state.gameId,
          action: command.action,
          turn: current.view?.turn ?? 0,
          stackSize: Object.keys(current.view?.stack ?? {}).length,
        });
        useSettings.getState().setFullControl(false);
      }
    }
    void session.respond(command).catch(() => undefined);
  }, [session, state.gameId, t, blockWarned, fastResolveStack, fullControl, holding]);
  const onResend = useCallback(() => void session.resend().catch(() => undefined), [session]);
  const onResync = useCallback(() => {
    void session.resync().then((resent) => {
      if (!resent) notify('Nothing to answer', "The game isn't waiting for you. It goes on as soon as the server is ready.");
    });
  }, [session]);
  // The ability/color prompt has no source id; keep the card through consecutive choices.
  const [choiceSource, setChoiceSource] = useState<string | null>(null);
  useEffect(() => session.store.subscribe((next) => {
    const kind = next.prompt?.kind;
    if (!next.awaitingServer && kind !== 'chooseAbility' && kind !== 'chooseChoice') setChoiceSource(null);
  }), [session]);
  // the blocker just chosen: the server's follow-up question ("Select attacker to block") doesn't say which it is
  const [lastBlocker, setLastBlocker] = useState<string | null>(null);
  // likewise the attacker, when the server asks what it attacks
  const [lastAttacker, setLastAttacker] = useState<string | null>(null);
  const [reviewing, setReviewing] = useState(false);
  const onClick = useCallback((id: string) => {
    const recipient = damageSplit?.assignment.recipients.findIndex((candidate) => candidate.id === id) ?? -1;
    if (damageSplit && recipient >= 0) {
      if (!session.getState().awaitingServer) damageSplit.add(recipient);
      return;
    }
    if (session.getState().interaction.mode === 'declareBlockers') setLastBlocker(id);
    if (session.getState().interaction.mode === 'declareAttackers') setLastAttacker(id);
    // what the click will likely do shows at once (prediction.ts), until the server's answer
    const { view: current, interaction: now } = session.getState();
    if (session.click(id, predict(current, now, id))) setChoiceSource(id);
  }, [session, damageSplit]);

  const blockDrop = useBlockDrag(session, state);
  const onBlockDrop = useCallback((blockerId: string, attackerId: string) => {
    setLastBlocker(blockerId);
    return blockDrop(blockerId, attackerId);
  }, [blockDrop]);

  const myId = board.me?.player.playerId ?? null;
  const onBatchSelect = useBatchTarget(session, state, mode === 'play');
  usePickIdentical(session, state, automation.pickIdentical && mode === 'play');
  useAutoTargetPlayer(session, state, myId, automation.autoTargetPlayer && mode === 'play');
  useSmartPreselect(session, state, myId, automation.smartPreselect && mode === 'play');
  const attackDrop = useAttackTarget(session, state, myId, automation.attackPlayerByDefault && mode === 'play');
  const attackMany = useAttackGroups(session, state, mode === 'play' && !state.gameOver);
  const commanders = useMemo(() => commandersByPlayer(view), [view]);
  const [cmdrMemory, setCmdrMemory] = useState<CommanderDamageMemory>(NO_COMMANDER_DAMAGE_MEMORY);
  const nextCmdrMemory = useMemo(() => rememberCommanderDamage(cmdrMemory, commanders), [cmdrMemory, commanders]);
  if (nextCmdrMemory !== cmdrMemory) setCmdrMemory(nextCmdrMemory);
  const hasCommanders = commanders.size > 0 || nextCmdrMemory.size > 0;
  // commander damage breakdown toggle (starts collapsed in multiplayer so left-column plates stay clear of creatures)
  const [cmdrExpanded, setCmdrExpanded] = useState<boolean | undefined>(undefined);
  const cmdrShown = cmdrExpanded ?? board.opponents.length <= 1;
  const damageTaken = useCallback(
    (player: PlayerView) => commanderDamageTo(player, commanders, nextCmdrMemory).map((hit) => ({ name: hit.commander.name, amount: hit.amount })),
    [commanders, nextCmdrMemory],
  );
  useAutoPay(session, state, actingBoard, autoPay && !fullControl && mode === 'play', {
    hybrid: automation.autoPayHybrid,
    anyColor: automation.autoPayAnyColor,
    painful: automation.autoPayPainful,
    afterX: automation.autoPayX,
  });
  useAutoCrew(session, state, actingBoard, automation.autoCrew && mode === 'play');
  useSkipSingleChoice(session, state, automation.skipSingleChoice && mode === 'play');
  useAutoDamage(session, state, mode === 'play' ? damageSplit : null, { plain: automation.autoAssignDamage, trample: automation.autoAssignTrample });
  // holding priority means the player wants every stop
  const autoPassing = useAutoPass(session, state, !holding, passTurn && mode === 'play', fastBatchPass);
  useGameCues(state, myId, !!autoPassing);
  useAutoOrder(session, state);
  // the players' own looks (servers with accounts), refreshed during the match so late uploads reach every seat
  const playerNames = (view?.players ?? []).map((player) => player.name).join('\n');
  const looks = usePlayerLooks(playerNames.split('\n'), true);
  const lookOf = useCallback((player: PlayerView | undefined): PlayerLook | undefined => (player?.name ? looks[player.name.trim().toLowerCase()] ?? undefined : undefined), [looks]);
  // Phase 6 Pet Bond Tier 2+: reactive table emotes on Commander cast, clutch low-life survival, or match win
  const myLook = lookOf(board.me?.player);
  const myBondTier = myLook?.petTier ?? 1;
  const myLife = board.me?.player.life;
  const myCommandersOnBoard = useMemo(
    () => (myId ? (commanders.get(myId) ?? []).filter((c) => c.zone === 'battlefield').map((c) => c.id).sort().join(',') : ''),
    [commanders, myId],
  );
  const petTrackRef = useRef<{ life?: number; cmds: string; won: boolean }>({ life: undefined, cmds: '', won: false });
  const [petReaction, setPetReaction] = useState<{ count: number; line?: string } | null>(null);
  useEffect(() => {
    const prev = petTrackRef.current;
    let line: string | null = null;
    if (myBondTier >= 2 && myLook?.pet) {
      const won = Boolean(state.gameOver && /\bwon\b/i.test(state.gameOver));
      if (won && !prev.won) {
        line = 'Victory!';
      } else if (myCommandersOnBoard && myCommandersOnBoard !== prev.cmds && myCommandersOnBoard.length > prev.cmds.length) {
        line = 'Command!';
      } else if (myLife !== undefined && prev.life !== undefined && prev.life > 3 && myLife > 0 && myLife <= 3) {
        line = 'Hold on!';
      }
      prev.won = won;
    }
    prev.life = myLife;
    prev.cmds = myCommandersOnBoard;
    if (line) {
      setPetReaction((current) => ({ count: (current?.count ?? 0) + 1, line }));
    }
  }, [myBondTier, myLook?.pet, myLife, myCommandersOnBoard, state.gameOver]);
  const mine = board.me?.isMe ? deckSleeves.mine : playerSleeve(lookOf(board.me?.player), deckSleeves.mine);
  const sleeves = useMemo(() => ({
    ...deckSleeves, mine,
    theirs: SLEEVE_COLORS.find((color) => color !== mine.toLowerCase() && color !== SLEEVE_COLORS[0]) ?? SLEEVE_COLORS[2],
  }), [deckSleeves, mine]);
  const theirSleeves = useMemo(
    () => {
      void catalog;
      return new Map(board.opponents.map((opponent) => [opponent.player.playerId!, opponentSleeve(lookOf(opponent.player), mine, sleeves.theirs)]));
    },
    [board.opponents, lookOf, mine, sleeves.theirs, catalog],
  );
  const sleeveOf = useCallback(
    (card: CardView) => (card.controllerId && card.controllerId !== myId ? theirSleeves.get(card.controllerId) ?? sleeves.theirs : sleeves.mine),
    [myId, sleeves, theirSleeves],
  );
  const originOf = useCallback((card: CardView) => (card.controllerId && card.controllerId !== myId ? `hand:${card.controllerId}` : undefined), [myId]);

  // games inside an event lead back to the event; others back to Play
  const eventId = useEvents((events) => events.currentTournamentId);
  const returnPath = usePlay((play) => play.returnPath);
  // Career matches come back through their rewards (the return path); any other counted game shows what it paid on
  // the way out too, unless the player hid progression (B265, B312)
  const career = !!returnPath?.startsWith('/career');
  // the Rust host plays its games itself, with its own practice tools, advice and saves; a Career game never goes
  // to it, so its counted hints and take-back stay Java's
  const rustGame = engineOf(view) === 'rust';
  const vsAi = board.opponents.length > 0 && board.opponents.every((opponent) => opponent.player.isHuman === false);
  useOpponentVoice(state, myId, career);
  const rewardsAfter = mode === 'play' && !!state.gameOver && !eventId && !career
    && !(vsAi && usePlay.getState().lastOptions.practice) && progressionShown();
  // a match against people (not in an event or Career) was found on Tables, and leads back there
  const vsPeople = mode === 'play' && !eventId && !career && board.opponents.length > 0 && !vsAi;
  const exit = useCallback((rewards: boolean) => {
    if (onLeave) {
      onLeave();
      return;
    }
    useGames.getState().close(state.gameId);
    const back = eventId ? `/event/${eventId}` : vsPeople ? '/tables' : returnPath ?? '/';
    navigate(rewards ? `/career/rewards?game=${encodeURIComponent(state.gameId)}&back=${encodeURIComponent(back)}` : back);
  }, [navigate, state.gameId, eventId, returnPath, onLeave, vsPeople]);
  // the rewards beat shows on the game-over screen itself (B277): leaving goes straight back, Details opens the screen
  const leave = useCallback(() => exit(false), [exit]);
  const deckId = usePlay((play) => play.deckId);
  const playOpponentDecks = usePlay((play) => play.opponentDecks);
  // players see who is watching them too
  const watchers = useWatchers(state.gameId, mode === 'play' && !state.gameOver);
  // between games of a match the server deals the next game by itself: show the score, not a way out
  const betweenGames = useMemo(() => {
    const progress = mode === 'play' ? matchProgress(state.endInfo) : null;
    return progress && !progress.over ? progress : null;
  }, [mode, state.endInfo]);
  const playAgain = useCallback(() => {
    const { lastOptions } = usePlay.getState();
    exit(false);
    if (deckId) void usePlay.getState().playVsAi(deckId, lastOptions);
  }, [exit, deckId]);

  // the arrow starts at the spell being cast (top of the stack) while choosing targets, or at whichever stack item is hovered
  const hoveredStackId = useMatchUi((ui) => ui.hoveredStackId);
  const choosingTargets = interaction.mode === 'target' && !awaitingServer;
  const activeStackItem = useMemo(
    () => (choosingTargets ? stack[0] ?? null : ((hoveredStackId ? stack.find((item) => item.id === hoveredStackId) : null) ?? stack[0] ?? null)),
    [choosingTargets, hoveredStackId, stack],
  );
  const arrowSource = activeStackItem?.id ?? null;
  const arrowTargets = useMemo(() => {
    if (choosingTargets) return [...interaction.selected];
    return (activeStackItem?.targets ?? []).filter(Boolean) as string[];
  }, [choosingTargets, interaction.selected, activeStackItem]);

  const prompt = interaction.prompt;
  const activeScheme = useMatchUi((state) => state.activeScheme);
  // the permanent a question is asked for stays marked while it's open (#227)
  const promptSource = useMemo(() => (awaitingServer ? null : promptSourceId(prompt)), [awaitingServer, prompt]);
  useEffect(() => useMatchUi.setState({ promptSource }), [promptSource]);
  const targeting = interaction.mode === 'target' && !awaitingServer;
  // the decision corner names the blocker when the server asks which attacker it blocks
  // while paying: what is still owed, and for what
  const payment = useMemo(() => (interaction.mode === 'payMana' && prompt?.kind === 'playMana' ? parsePayment(prompt) : null), [interaction.mode, prompt]);
  const cornerInteraction = useMemo(() => {
    if (damageSplit) return damageCorner(interaction, damageSplit);
    if (payment?.cost && !(prompt?.kind === 'playMana' && prompt.isX)) {
      const base = payment.sourceName ? `Pay ${payment.cost} for ${payment.sourceName}` : `Pay ${payment.cost}`;
      const special = prompt?.kind === 'playMana' ? prompt.specialLabel : null;
      // Improvise/Convoke/Delve lock mana abilities once used (MTG 601.2g/h, #488): guide the order
      if (special) {
        const hint = interaction.clickable.size > 0
          ? ` — tap mana sources first, then use ${special}`
          : ` — use ${special} or Cancel to tap lands first`;
        return { ...interaction, headline: `${base}${hint}` };
      }
      if (interaction.clickable.size === 0 && payment.sourceId && view?.stack?.[payment.sourceId]?.rules?.some((rule) => /\b(improvise|convoke|delve)\b/i.test(rule))) {
        return { ...interaction, headline: `${base} — mana abilities are locked; Cancel to tap lands first` };
      }
      return { ...interaction, headline: base };
    }
    // attackers go at the player on a click, so say how to send one at a planeswalker or battle instead
    if (interaction.mode === 'declareAttackers' && automation.attackPlayerByDefault && attackDrop.targets.size > 0) {
      return { ...interaction, headline: `${interaction.headline}. Drag one onto a planeswalker or battle to attack it` };
    }
    if (interaction.mode === 'priority' && interaction.mainButton?.label === 'Resolve' && fastResolveStack && !fullControl && !holding && topStrictRun && topStrictRun.count >= FAST_RESOLVE_THRESHOLD) {
      return { ...interaction, mainButton: { ...interaction.mainButton, label: `Resolve ×${topStrictRun.count}` } };
    }
    const viewScheme = (view as (GameView & { activeScheme?: { name?: string; text?: string } | null }) | null | undefined)?.activeScheme;
    const promptScheme = (prompt?.options?.scheme && typeof prompt.options.scheme === 'object')
      ? (prompt.options.scheme as { name?: string; text?: string })
      : null;
    const schemeName = promptScheme?.name?.trim() || viewScheme?.name?.trim() || activeScheme?.name?.trim() || null;
    if (interaction.mode !== 'target' || !/attacker to block/i.test(prompt?.text ?? '') || !lastBlocker) {
      if (schemeName && !interaction.sourceLabel && !interaction.headline.toLowerCase().includes(schemeName.toLowerCase()) && (interaction.mode === 'target' || interaction.mode === 'question' || interaction.mode === 'panel')) {
        return { ...interaction, sourceLabel: `Scheme: ${schemeName}` };
      }
      return interaction;
    }
    const blocker = board.me?.front.flatMap((group) => group.members).find((card) => card.id === lastBlocker);
    return blocker ? { ...interaction, headline: `Which attacker does ${blocker.name} block?` } : interaction;
  }, [interaction, prompt, board.me, lastBlocker, damageSplit, payment, automation.attackPlayerByDefault, attackDrop.targets, view, fastResolveStack, fullControl, holding, topStrictRun, activeScheme]);
  const pregame = !view?.step;
  const handIds = useMemo(() => new Set(hand.map((card) => card.id!)), [hand]);
  // the server names the pre-game choices (who starts, the London mulligan's bottom cards); older servers are recognized
  // by what can be chosen
  const pregamePick = useMemo(
    () => (interaction.mode === 'target' ? pregameChoice(prompt, { pregame, clickable, handIds, playerIds: board.players }) : null),
    [interaction.mode, prompt, pregame, clickable, handIds, board.players],
  );
  // London mulligan: choose cards from the opening hand to put on the bottom
  const choosingFromHand = pregamePick === 'mulliganBottom';
  // a target among graveyard or exiled cards (the server sends only their ids): those zones aren't on the board
  const offBoard = useMemo(
    () => (interaction.mode === 'target' && !pregamePick ? offBoardTargets(view, clickable) : null),
    [interaction.mode, pregamePick, view, clickable],
  );
  const isAbilityPick = prompt?.kind === 'target' && (prompt.options.queryType === 'PICK_ABILITY' || isTriggerOrderPrompt(prompt));
  const pickerCards = interaction.mode === 'pickCards' && prompt?.kind === 'target' && prompt.cards
    ? Object.values(prompt.cards)
    : isAbilityPick && prompt?.kind === 'target' && prompt.targets.length > 0
      ? prompt.targets.map((id) => ({ id, name: 'Ability', isAbility: true } as CardView))
      : choosingFromHand ? hand : offBoard;
  // mixed targeting (board permanents plus exile/graveyard cards): keep the board open and offer a button for the off-board subset
  const mixedOffBoardIds = useMemo(() => {
    if (interaction.mode !== 'target' || pregamePick || pickerCards) return [] as string[];
    const ids = new Set<string>(clickable);
    for (const id of interaction.selected) ids.add(id);
    return [...ids];
  }, [interaction.mode, pregamePick, pickerCards, clickable, interaction.selected]);
  const mixedOffBoard = useMemo(
    () => (mixedOffBoardIds.length > 0 ? mixedOffBoardTargets(view, mixedOffBoardIds) : []),
    [view, mixedOffBoardIds],
  );
  // the server counts picks in the message ("... (selected 2 of 3)"), so the count is left out of the prompt's identity
  const mixedPromptKey = interaction.mode === 'target' && prompt?.kind === 'target' ? prompt.text.replace(/ \(selected \d+[^)]*\)/, '') : null;
  const [mixedPickerKey, setMixedPickerKey] = useState<string | null>(null);
  // another question (ADD then REMOVE, the next Time Travel...) starts with the picker closed
  if (prompt && mixedPickerKey !== null && (prompt.kind !== 'target' || (mixedPromptKey !== null && mixedPromptKey !== mixedPickerKey))) setMixedPickerKey(null);
  const showMixedPicker = mixedPromptKey !== null && mixedPickerKey === mixedPromptKey && mixedOffBoard.length > 0 && !awaitingServer;
  const activePickerCards = pickerCards ?? (showMixedPicker ? mixedOffBoard : null);
  const canAct = mode === 'play' && !state.gameOver;
  const proliferatePrompt = canAct && interaction.mode === 'target' && !activePickerCards && isProliferate(prompt);
  const proliferateMine = useMemo(
    () => (proliferatePrompt ? proliferateMyTargets(prompt, view, myId) : []),
    [proliferatePrompt, prompt, view, myId],
  );
  const batchOrder = useBatchOrder(session, state, activePickerCards, canAct);
  const onTriggerOrderCommand = useCallback((command: Command) => {
    batchOrder.cancel();
    onCommand(command);
  }, [batchOrder, onCommand]);
  const confirmTargets = useSettings((settings) => settings.settings.confirmTargets) && canAct && !activePickerCards && !pregamePick;
  // a tap on the table: a target waits for Confirm, and a second tap lets it go
  const onTableClick = useCallback((id: string) => {
    const { interaction: asked, view: current, awaitingServer: busy } = session.getState();
    if (!confirmTargets || busy || !confirmsTarget(asked, current, id)) {
      onClick(id);
      return;
    }
    setPicked((now) => (now?.prompt === asked.prompt && now.id === id ? null : { prompt: asked.prompt, id }));
  }, [session, confirmTargets, onClick]);
  // one more from a stack of identical permanents is a tap like any other; several at once are meant
  const onStackSelect = useCallback(
    (ids: readonly string[]) => (ids.length === 1 ? onTableClick(ids[0]) : onBatchSelect(ids)),
    [onTableClick, onBatchSelect],
  );
  // several opponents: the server asks what each attacker attacks
  const defenders = useMemo(() => (canAct && !awaitingServer ? defenderChoice(prompt, view) : null), [canAct, awaitingServer, prompt, view]);
  const attackerName = useMemo(() => {
    const forced = /\(([^)]+)\)\s*$/.exec(prompt?.text ?? '')?.[1];
    if (forced) return forced;
    // the creature the question is about: the one just clicked, or one put onto the battlefield attacking
    return defenders ? askedAttacker(view, myId, lastAttacker)?.name ?? null : null;
  }, [prompt, defenders, view, myId, lastAttacker]);
  // a yes/no question about cards an effect just looked at or revealed (Explore, Cascade, Curator of Destinies...)
  const askCards = useMemo(() => (canAct ? askedAboutCards(prompt, reveals, view)?.cards ?? null : null), [canAct, prompt, reveals, view]);
  // face-up pile for Curator of Destinies (#485): falls back to the latest face-up pile reveal if secondMessage lacked an id
  const panelCards = useMemo(() => {
    if (askCards) return askCards;
    const faceUp = [...reveals].reverse().find((group) => /face-up pile|curator of destinies/i.test(group.source) || /face-up pile|curator of destinies/i.test(group.title));
    return faceUp?.cards ?? null;
  }, [askCards, reveals]);
  // announcing X: what the player could pay, when the server sets no limit
  const announceLimit = useMemo(() => (prompt?.kind === 'amount' ? xLimit(prompt, view, myId) : null), [prompt, view, myId]);
  // a concession takes effect when the player holding priority passes: name them while it is pending
  const priorityName = (view?.players ?? []).find((player) => player.hasPriority && player.playerId !== myId)?.name ?? null;
  const choosingStarter = pregamePick === 'startingPlayer';
  // peeking hides the active choice overlay so the player can inspect both the board and their hand (#476)
  const [peekingPrompt, setPeekingPrompt] = useState<typeof prompt>(null);
  const peeking = !!prompt && peekingPrompt === prompt;
  const setPeeking = useCallback((next: boolean) => setPeekingPrompt(next ? prompt : null), [prompt]);
  // one decision, one set of controls: an overlay owns the choice while it's open
  const overlayOpen = (interaction.mode === 'mulligan' || choosingStarter || !!activePickerCards || interaction.mode === 'panel') && !awaitingServer && !batchOrder.draining;
  const handHidden = (interaction.mode === 'mulligan' || choosingStarter || (!!activePickerCards && !peeking)) && (!awaitingServer || batchOrder.draining);
  // a choice among cards in hand (discard, reveal...): eligible cards take the decision edge
  const choosingInHand = interaction.mode === 'target' && !activePickerCards && [...clickable].some((id) => handIds.has(id));
  const opponentIds = useMemo(() => board.opponents.map((opponent) => opponent.player.playerId!), [board.opponents]);
  const matCloth = useSettings((state) => state.settings.matCloth);
  const matArt = useSettings((state) => state.settings.matArt);
  const matCard = useSettings((state) => state.settings.matCard);
  const myCloth = board.me?.isMe ? clothOf(matCloth) : lookCloth(lookOf(board.me?.player)) ?? clothOf(matCloth);
  const matStyle = clothStyle(myCloth);
  const myArt = matArt === 'none' ? null : matArt === 'card' ? matCard : sleeves.cover;
  const opponentArt = useMemo(() => board.opponents.map((opponent) => {
    const permanent = opponent.front[0]?.lead ?? opponent.back.find((group) => !(group.lead.cardTypes ?? []).includes('LAND'))?.lead;
    return permanent?.expansionSetCode && permanent.cardNumber
      ? { setCode: permanent.expansionSetCode, cardNumber: permanent.cardNumber, name: permanent.name }
      : null;
  }), [board.opponents]);
  // what the players earned for the table (touches.ts): opponents' cloths, arrow colors, hit sparks, stamps and land
  // styles. The lookups read the cosmetics catalog, so they run again when it arrives.
  const seated = useMemo(() => [board.me, ...board.opponents].filter((one): one is PlayerBoard => !!one), [board.me, board.opponents]);
  const theirCloths = useMemo(() => {
    void catalog;
    return board.opponents.map((opponent) => lookCloth(lookOf(opponent.player)));
  }, [catalog, board.opponents, lookOf]);
  const arrowTint = useMemo(() => {
    void catalog;
    return arrowTints(seated.map((one) => ({ look: lookOf(one.player), permanents: Object.keys(one.player.battlefield ?? {}) })));
  }, [catalog, seated, lookOf]);
  // keyed by text, so a new game view doesn't hand the effects and every card a new lookup (the catalog arriving
  // changes the text)
  const sparkKey = seated.map((one) => `${one.player.playerId}=${sparkColorOf(lookOf(one.player)) ?? ''}`).join(',');
  const landKey = seated.map((one) => `${one.player.playerId}=${landStyleKey(lookOf(one.player)) ?? ''}`).join(',');
  const sparks = useMemo(() => pairsOf(sparkKey), [sparkKey]);
  // token art: each player's chosen token pictures, mine from this browser (with the deck's), others' from their look
  const myTokenArt = useMyTokenArt();
  const tokenKey = JSON.stringify(seated.map((one) => [
    one.player.playerId,
    one === board.me && board.me.isMe ? myTokenArt ?? null : mergeChoices(lookOf(one.player)?.tokens, lookOf(one.player)?.deckTokens) ?? null,
  ]));
  const tokenArtOf = useMemo(() => {
    const byPlayer = new Map<string, TokenChoices>();
    for (const [id, choices] of JSON.parse(tokenKey) as [string, TokenChoices | null][]) if (choices) byPlayer.set(id, choices);
    return byPlayer.size > 0 ? (playerId: string) => byPlayer.get(playerId) : null;
  }, [tokenKey]);
  const landStyleOf = useMemo(() => {
    const lands = pairsOf(landKey);
    return lands.size > 0 ? (playerId: string) => lands.get(playerId) : null;
  }, [landKey]);
  const playerTokenChoices = useMemo(
    () => (JSON.parse(tokenKey) as [string, TokenChoices | null][]).map(([, choices]) => choices).filter((choices): choices is TokenChoices => !!choices),
    [tokenKey],
  );
  useWarmImages(view, { tokenArtOf, landStyleOf, playerTokenChoices });
  const imagesReady = useInitialImagesReady(view, 1200, { tokenArtOf, landStyleOf });
  // card styles (capsule machines): each player's worn paintings, keyed by text like the land styles
  const cardStylesSetting = useSettings((state) => state.settings.cardStyles);
  const styleKey = JSON.stringify(seated.map((one) => [
    one.player.playerId,
    cardStylesSetting === 'mine' && !(one === board.me && board.me.isMe) ? null : lookOf(one.player)?.cardStyles ?? null,
  ]));
  const cardStylesOf = useMemo(() => {
    const byPlayer = new Map<string, Record<string, string>>();
    for (const [id, worn] of JSON.parse(styleKey) as [string, Record<string, string> | null][]) if (worn) byPlayer.set(id, worn);
    return (playerId: string) => byPlayer.get(playerId);
  }, [styleKey]);
  const finishKey = JSON.stringify(seated.map((one) => [
    one.player.playerId,
    cardStylesSetting === 'mine' && !(one === board.me && board.me.isMe) ? null : lookOf(one.player)?.cardStyleFinishes ?? null,
  ]));
  const cardStyleFinishesOf = useMemo(() => {
    const byPlayer = new Map<string, Record<string, string>>();
    for (const [id, finishes] of JSON.parse(finishKey) as [string, Record<string, string> | null][]) if (finishes) byPlayer.set(id, finishes);
    return (playerId: string) => byPlayer.get(playerId);
  }, [finishKey]);
  const stamps = useMemo(() => {
    void catalog;
    return {
      mine: board.me?.isMe ? stampOf(lookOf(board.me.player)) : null,
      theirs: board.opponents.length === 1 ? stampOf(lookOf(board.opponents[0].player)) : null,
    };
  }, [catalog, board.me, board.opponents, lookOf]);

  const [plateRef, plateRight] = useRightEdge();
  // quick emotes (B298): players only, at their own seat
  const emotes = mode === 'play' && !!board.me?.isMe;

  return (
    // basic lands show their players' land styles anywhere on the stage (B301, ui/landStyles.ts)
    <LandStyleContext.Provider value={landStyleOf}><TokenArtContext.Provider value={tokenArtOf}><CardStyleContext.Provider value={cardStylesOf}><CardStyleFinishesContext.Provider value={cardStyleFinishesOf}><TableLightScope><Stage style={matStyle}>
      {(stage) => {
        // the stage widens with the window and the field takes the extra width; a portrait window gets the tall layout
        // "Match size" grows the creatures and the hand for a laptop screen (#147)
        const layout = matchLayout(stage, matchSize);
        // in multiplayer, eliminated opponents stop taking battlefield space so surviving opponents share the full width
        const livingOpponents = board.opponents.length > 1
          ? board.opponents.filter((opponent) => !opponent.player.hasLeft)
          : board.opponents;
        const collapseDead = board.opponents.length > 1 && livingOpponents.length > 0;
        const fieldSlotOf = (opponent: PlayerBoard, seatIndex: number): { index: number; count: number } | null => {
          if (!collapseDead) return { index: seatIndex, count: board.opponents.length };
          const activeIndex = livingOpponents.indexOf(opponent);
          return activeIndex >= 0 ? { index: activeIndex, count: livingOpponents.length } : null;
        };
        return (
          <div className={styles.layout} translate="no" data-phone={layout.actionRow > 0 ? '' : undefined} data-warming={imagesReady ? undefined : ''} style={{ ['--seam' as string]: `${layout.seam}px`, ['--hand-raise' as string]: `${layout.handRaise}px` }}>
            {/* an opponent's own cloth dyes their half of the table (B295); several opponents dye their columns */}
            {theirCloths.map((cloth, index) => {
              const opponent = board.opponents[index];
              const slot = opponent ? fieldSlotOf(opponent, index) : null;
              if (!cloth || !slot) return null;
              return (
                <div
                  key={opponent?.player.playerId ?? index}
                  className={slot.count === 1 ? styles.theirCloth : styles.theirClothColumn}
                  style={theirClothBox(cloth, slot.count === 1 ? null : layout.them(slot.index, slot.count))}
                  aria-hidden="true"
                />
              );
            })}
            <div className={styles.mat} aria-hidden="true" />
            {/* each half carries its player's deck art, printed faintly into the mat (in their cloth's dye) */}
            {board.opponents.map((opponent, index) => {
              const slot = fieldSlotOf(opponent, index);
              if (!slot) return null;
              const column = layout.them(slot.index, slot.count);
              return (
                <div key={opponent.player.playerId} className={styles.printTheirs} style={{
                  ...(theirCloths[index] ? clothStyle(theirCloths[index]) : {}),
                  ...(slot.count > 1 ? { left: column.left, width: column.width, right: 'auto' } : {}),
                }}>
                  <MatPrint cloth={theirCloths[index]} card={opponentArt[index]} enabled={matArt !== 'none'} />
                </div>
              );
            })}
            <div className={styles.printMine}><MatPrint cloth={myCloth} card={myArt} enabled={matArt !== 'none'} chosenCard={matArt === 'card'} /></div>
            <div className={styles.seam} aria-hidden="true" />
            {/* under the hand and the controls, over the mat */}
            <Stitch inset={10} radius={22} zIndex={2} />

            {board.opponents.map((opponent, index) => (
              <OpponentSide
                key={opponent.player.playerId}
                board={opponent}
                index={index}
                count={board.opponents.length}
                fieldSlot={fieldSlotOf(opponent, index)}
                sleeve={theirSleeves.get(opponent.player.playerId!) ?? sleeves.theirs}
                look={lookOf(opponent.player)}
                handCount={opponent.player.handCount ?? 0}
                revealed={control && control.player.playerId === opponent.player.playerId
                  ? control.hand
                  : revealedInHand(revealedHands, opponent.player.playerId)}
                clickable={clickable}
                selected={interaction.selected}
                attacking={attacking}
                targeting={targeting}
                blocking={blocking}
                spreadStacks={mappingBlockers}
                onClick={onTableClick}
                onBatchSelect={onStackSelect}
                pending={pending}
                deciding={!!opponent.player.hasPriority && interaction.mode === 'waiting'}
                layout={layout}
                commanders={commanders.get(opponent.player.playerId!) ?? NO_COMMANDERS}
                commanderDamage={damageTaken(opponent.player)}
                commanderDamageExpanded={cmdrExpanded}
                outOfRange={!inRange(view, myId, opponent.player.playerId!)}
                isPartner={isTeammate(board.me?.player, opponent.player)}
              />
            ))}

            {board.me && (
              <>
                <Battlefield board={board.me} sleeve={sleeves.mine} clickable={clickable} selected={chosen} attacking={attacking} blocking={blocking} targeting={targeting} spreadStacks={mappingBlockers} onClick={onTableClick} onBatchSelect={onStackSelect} pending={pending} onBlockDrop={interaction.mode === 'declareBlockers' && canAct ? onBlockDrop : interaction.mode === 'declareAttackers' && canAct ? attackDrop.onDrop : undefined} dropTargets={interaction.mode === 'declareAttackers' ? attackDrop.targets : undefined} place={layout.me} />
                <div ref={plateRef} className={styles.myPlate} style={layout.myPlate}>
                  <PlayerPlate
                    player={board.me.player}
                    isMe={board.me.isMe}
                    sleeve={sleeves.mine}
                    look={lookOf(board.me.player)}
                    targetable={clickable.has(board.me.player.playerId!)}
                    selected={interaction.selected.has(board.me.player.playerId!)}
                    deciding={canAct && interaction.mode !== 'waiting'}
                    onClick={() => onTableClick(board.me!.player.playerId!)}
                    toPay={canAct && !awaitingServer ? payment?.cost : null}
                    payable={canAct ? clickable : undefined}
                    onPay={onClick}
                    commanderDamage={damageTaken(board.me.player)}
                    commanderDamageExpanded={cmdrExpanded}
                  />
                  {myLook?.pet && (
                    <div className={styles.myPet}>
                      <PetSpot
                        pet={myLook.pet}
                        owner={board.me.player.name ?? ''}
                        isMe={board.me.isMe}
                        tier={myLook.petTier}
                        style={myLook.petStyle}
                        reaction={petReaction}
                      />
                    </div>
                  )}
                  {emotes && <EmoteButton gameId={state.gameId} />}
                </div>
                <div className={styles.myPiles} style={layout.myPiles}>
                  <Piles
                    player={board.me.player}
                    sleeve={sleeves.mine}
                    isMe={board.me.isMe}
                    commanders={myId ? commanders.get(myId) : undefined}
                    clickable={canAct ? clickable : undefined}
                    onCast={onTableClick}
                    inHand={offZoneInHand}
                    commandFrame={myLook?.commandFrame}
                  />
                </div>
              </>
            )}

            <Reveals groups={reveals} myPlayerId={myId} opponentIds={opponentIds} autoDismiss={autoDismissReveals} />
            <StackZone items={stack} view={view} scale={clampStackScale(stackScale)} clickable={clickable} selected={interaction.selected} sleeveOf={sleeveOf} onClick={onTableClick} originOf={originOf} aside={interaction.mode === 'target' || damageSplit ? layout.stackAside : null} />
            <PhaseLadder
              step={view?.step}
              myTurn={!spectating && !!myId && view?.activePlayerId === myId}
              turn={view?.turn ?? 0}
              started={!!view?.activePlayerId && !!view?.step}
              activeName={spectating ? view?.activePlayerName ?? null : null}
              daytime={view?.daytime}
            />

            {board.me && seatHand && (
              <Hand
                cards={seatHand.cards}
                faceDown={seatHand.faceDown}
                label={`${board.me.player.name ?? 'Player'}'s hand`}
                clickable={EMPTY}
                selected={EMPTY}
                sleeve={sleeves.mine}
                onPlay={ignore}
                playLine={0}
                libraryOrigin={`library:${board.me.player.playerId}`}
                cardWidth={layout.handCard}
                minSpread={layout.handMinSpread}
                lean={layout.handLean}
              />
            )}
            {board.me && !handHidden && mode === 'play' && (
              <Hand
                cards={handAndPlayables}
                label={showingControlledHand && control ? t('match.hand.controlled', { name: control.player.name ?? '' }) : undefined}
                controlledLabel={showingControlledHand && control ? t('match.hand.controlled', { name: control.player.name ?? '' }) : undefined}
                switchHandLabel={control
                  ? (showingControlledHand
                    ? t('match.hand.switchMine')
                    : t('match.hand.switchControlled', { name: control.player.name ?? '' }))
                  : undefined}
                onSwitchHand={control ? onSwitchHand : undefined}
                fromZone={fromZone}
                revealedKeys={myRevealedKeys}
                choosing={choosingInHand}
                clickable={overlayOpen ? EMPTY : clickable}
                selected={interaction.selected}
                pending={pending}
                sleeve={sleeves.mine}
                onPlay={onTableClick}
                onReorder={showingControlledHand ? undefined : onReorderHand}
                reorderCount={hand.length}
                playLine={layout.playLine}
                libraryOrigin={`library:${board.me.player.playerId}`}
                cardWidth={layout.handCard}
                minSpread={layout.handMinSpread}
                lean={layout.handLean}
                // wide: the fan keeps clear of your seat (it grows sideways with counters) and of the decision corner
                clearLeft={layout.tall || !plateRight ? 0 : plateRight + HAND_SEAT_GAP + (emotes ? EMOTE_BUTTON_ROOM : 0)}
                clearRight={layout.handClearRight}
              />
            )}

            {mode === 'play' ? (
              !overlayOpen && !state.gameOver && <ActionCluster
                interaction={cornerInteraction}
                awaiting={awaitingServer}
                status={state.status}
                canAct={canAct}
                special={!!view?.special}
                holdingPriority={holding}
                undoable={(board.me?.player.statesSavedSize ?? 0) > 0}
                autoPassing={!!autoPassing}
                extra={
                  prompt?.kind === 'ask'
                    ? <AlwaysAnswerMenu gameId={state.gameId} prompt={prompt} onCommand={onCommand} />
                    : proliferatePrompt && (proliferateMine.length > 0 || interaction.selected.size > 0)
                      ? (
                        <>
                          {proliferateMine.length > 0 && (
                            <Button variant="print" size="md" onClick={() => onBatchSelect(proliferateMine)}>
                              {`All mine (${proliferateMine.length})`}
                            </Button>
                          )}
                          {interaction.selected.size > 0 && (
                            <Button variant="quiet" size="md" onClick={() => onBatchSelect([...interaction.selected])}>
                              {`Clear (${interaction.selected.size})`}
                            </Button>
                          )}
                        </>
                      )
                      : canAct && interaction.mode === 'target' && !activePickerCards && mixedOffBoard.length > 0
                        ? <Button variant="print" size="md" onClick={() => setMixedPickerKey(mixedPromptKey)}>{`Exile / graveyard (${mixedOffBoard.length})`}</Button>
                        : undefined
                }
                fullControl={fullControl}
                onFullControl={onFullControl}
                passTurn={passTurn}
                onPassTurn={onPassTurn}
                activeSkip={activeSkip}
                onCancelSkip={onCancelSkip}
                autoAnswers={canAct ? <ActiveAutoAnswers gameId={state.gameId} onCommand={onCommand} /> : undefined}
                stalled={state.stalled}
                conceding={state.conceding ? { waitingOn: priorityName } : null}
                warning={blockWarned && blockWarned.prompt === interaction.prompt ? blockWarned.text : null}
                cards={askCards}
                onResend={onResend}
                onResync={onResync}
                onCommand={onCommand}
              />
            ) : (
              <SpectatorBar session={session} state={state} onLeave={leave} />
            )}

            {damageSplit && canAct && !awaitingServer && <DamageAssigner split={damageSplit} />}
            {canAct && <CombatPreview view={view} mode={interaction.mode} defenderColors={defenderColors} />}
            {canAct && !awaitingServer && !overlayOpen && (
              <CombatAttackersBar
                view={view}
                myId={myId}
                interaction={interaction}
                clickable={clickable}
                blockerName={lastBlocker ? board.me?.front.flatMap((group) => group.members).find((card) => card.id === lastBlocker)?.name ?? null : null}
                sleeveOf={sleeveOf}
                onPick={onTableClick}
              />
            )}
            {canAct && interaction.mode === 'declareAttackers' && !overlayOpen && (
              <AttackGroups
                groups={attackMany.groups}
                wanted={attackMany.wanted}
                busy={attackMany.busy}
                remaining={attackMany.remaining}
                onWant={attackMany.want}
                onStop={attackMany.stop}
                defenders={attackMany.defenders}
                defender={attackMany.defender}
                onDefender={attackMany.setDefender}
              />
            )}
            {defenders && (attackDrop.manualDefender || !(automation.attackPlayerByDefault && defaultDefender(defenders))) && <DefenderPicker attacker={attackerName} options={defenders} onPick={onClick} />}
            <Vfx
              view={view}
              myPlayerId={myId}
              sparks={sparks}
              sleeveOf={(id) => (id === myId ? sleeves.mine : theirSleeves.get(id) ?? sleeves.theirs)}
            />
            <CommanderCastOverlay view={view} myPlayerId={myId} lookOf={lookOf} />
            <Arrows sourceId={arrowSource} targetIds={arrowTargets} live={choosingTargets} attacks={attacks} leads={leads} tints={arrowTint} defenderColors={defenderColors} />
            <PlaneBanner view={view} playable={clickable} canAct={canAct && !awaitingServer} onRoll={onClick} />
            <SchemeBanner view={view} />
            <DieRollBanner />
            <EmoteBubbles view={view} gameId={state.gameId} />
            {mode === 'play' && <Coach view={view ?? null} mode={choosingStarter ? 'panel' : interaction.mode} awaiting={awaitingServer} gameOver={!!state.gameOver} />}
            {mode === 'play' && <LessonCoach gameId={state.gameId} view={view ?? null} mode={choosingStarter ? 'panel' : interaction.mode} awaiting={awaitingServer} gameOver={!!state.gameOver} />}
            <GameLog gameId={state.gameId} notices={state.notices} canChat={mode !== 'replay'} view={view} replayLog={replayLog} delayMs={state.broadcastDelayMs} inOrder={session.inOrder} />
            {mode === 'watch' && !view && state.broadcastDelayMs > 0 && (
              <p className={styles.delayNote} role="status">
                The table appears in {delayLabel(Math.round(state.broadcastDelayMs / 1000))}: the broadcast delay holds the game back.
              </p>
            )}
            {mode === 'play' && <WatcherCount watchers={watchers} className={styles.watchers} />}
            <EngineBadge gameId={state.gameId} view={view} showNotice={mode === 'play' && !state.gameOver} />
            <GameMenu
              gameId={state.gameId}
              currentTurn={view?.turn}
              commanderToggle={hasCommanders ? { shown: cmdrShown, toggle: () => setCmdrExpanded(!cmdrShown) } : null}
              quests={mode === 'play' && !state.gameOver}
              practice={mode === 'play' && !state.gameOver && !career && board.opponents.length > 0 && board.opponents.every((opponent) => opponent.player.isHuman === false)}
              solo={mode === 'play' && !state.gameOver && !career && !eventId && vsAi && (view?.turn ?? 0) > 0}
              careerAssists={mode === 'play' && !state.gameOver && career && !rustGame && !eventId && vsAi && (view?.turn ?? 0) > 0}
              vsAi={vsAi}
              onSaved={() => exit(false)}
              canConcede={canAct}
              onConcede={() => onCommand({ type: 'action', action: 'CONCEDE' })}
              onLeave={leave}
              escapeBlocked={
                overlayOpen
                || Boolean(state.gameOver)
                || Boolean(shownDungeon)
                || reviewing
                || (canAct && (!awaitingServer || interaction.mode === 'payMana') && interaction.secondaryButtons.some((button) => button.label === 'Cancel'))
              }
              rollback={canAct && !!view?.rollbackTurnsAllowed && (view?.turn ?? 0) > 0
                ? { ready: interaction.mode === 'priority' && !awaitingServer, request: () => onCommand({ type: 'action', action: 'ROLLBACK_TURNS', data: 0 }) }
                : null}
            />

            {interaction.mode === 'mulligan' && !awaitingServer && (
              <MulliganOverlay hand={hand} interaction={interaction} sleeve={sleeves.mine} onCommand={onCommand} />
            )}
            {choosingStarter && board.me && !awaitingServer && (
              <StartingPlayerOverlay
                me={{ id: board.me.player.playerId!, name: board.me.player.name ?? 'You' }}
                opponents={board.opponents.map((opponent) => ({ id: opponent.player.playerId!, name: opponent.player.name ?? 'Opponent' }))}
                onChoose={onClick}
              />
            )}
            {activePickerCards && !awaitingServer && !batchOrder.draining && (
              batchOrder.spec ? (
                <CardOrderPicker
                  spec={batchOrder.spec}
                  cards={activePickerCards}
                  sleeve={sleeves.mine}
                  headline={interaction.headline}
                  footer={prompt ? <TriggerOrderOptions gameId={state.gameId} prompt={prompt} onCommand={onTriggerOrderCommand} /> : undefined}
                  peeking={showMixedPicker ? false : peeking}
                  onPeekChange={showMixedPicker ? (next) => { if (next) setMixedPickerKey(null); } : setPeeking}
                  onConfirm={batchOrder.submit}
                />
              ) : (
                <CardPicker
                  title={choosingFromHand ? 'Put cards on the bottom' : 'Choose cards'}
                  cards={activePickerCards}
                  interaction={interaction}
                  sleeve={sleeves.mine}
                  footer={prompt ? <TriggerOrderOptions gameId={state.gameId} prompt={prompt} onCommand={onTriggerOrderCommand} /> : undefined}
                  peeking={showMixedPicker ? false : peeking}
                  onPeekChange={showMixedPicker ? (next) => { if (next) setMixedPickerKey(null); } : setPeeking}
                  onCommand={onCommand}
                />
              )
            )}
            {interaction.mode === 'panel' && prompt && !awaitingServer && (
              <ChoicePanel
                prompt={prompt}
                sourceId={choiceSource ?? promptSourceId(prompt)}
                sourceInHand={prompt.kind === 'chooseAbility' && prompt.choices.length === 1 && (
                  Boolean((choiceSource ?? promptSourceId(prompt)) && view?.myHand?.[choiceSource ?? promptSourceId(prompt)!])
                  || Boolean(abilityChooserSource(prompt.text) && Object.values(view?.myHand ?? {}).some((card) => card.name === abilityChooserSource(prompt.text)))
                )}
                stackActive={Object.keys(view?.stack ?? {}).length > 0}
                dungeon={myDungeon}
                revealedCards={panelCards}
                sleeve={sleeves.theirs}
                view={view}
                myPlayerId={myId}
                peeking={peeking}
                onPeekChange={setPeeking}
                onCommand={onCommand}
                xLimit={announceLimit}
                startAtLimit={automation.xDefaultsToMax}
              />
            )}
            {viewer && (
              <ZoneViewer
                {...viewer}
                clickable={canAct && targeting ? clickable : undefined}
                selected={canAct && targeting ? interaction.selected : undefined}
                onPick={canAct && targeting ? onClick : undefined}
                onClose={() => openViewer(null)}
              />
            )}
            {shownDungeon && shownDungeonPlayer && (
              <DungeonViewer
                title={shownDungeonPlayer.playerId === board.me?.player.playerId ? `Your dungeon: ${shownDungeon.name}` : `${shownDungeonPlayer.name}'s dungeon: ${shownDungeon.name}`}
                dungeon={shownDungeon}
                onClose={() => openDungeon(null)}
              />
            )}
            {state.gameOver && betweenGames && (
              <BetweenGames
                progress={betweenGames}
                won={state.endInfo?.won ? true : /\bdraw\b/i.test(state.endInfo?.gameInfo ?? '') ? null : false}
                onLeave={leave}
                leaveLabel={eventId ? 'Back to the event' : 'Leave match'}
                concedes={!eventId}
              />
            )}
            {state.gameOver && !betweenGames && (
              <GameOverOverlay
                message={state.gameOver}
                endInfo={state.endInfo}
                myName={board.me?.player.name ?? null}
                onLeave={leave}
                leaveLabel={eventId ? 'Back to the event' : career ? 'Back to Career' : vsPeople ? t('match.end.backToTables') : 'Back to Play'}
                // a rematch is only dealt against the computer; people go back to Tables
                onPlayAgain={mode === 'play' && deckId && !eventId && vsAi ? playAgain : undefined}
                onReview={mode === 'play' && vsAi && board.me ? () => setReviewing(true) : undefined}
                onViewLog={() => useMatchUi.getState().toggleLog(true)}
                rewards={rewardsAfter ? <Suspense fallback={null}><RewardsBeat gameId={state.gameId} onDetails={() => exit(true)} /></Suspense> : undefined}
                stamps={stamps}
                opponentDecks={vsAi && deckId ? playOpponentDecks : undefined}
              />
            )}
            {reviewing && (
              <Dialog open onOpenChange={(open) => !open && setReviewing(false)} title="Game review" width="lg">
                <GameReview gameId={state.gameId} me={board.me?.player.name ?? null} onNavigate={() => setReviewing(false)} />
              </Dialog>
            )}
            <CardZoom large={spectating && largeZoom} big={bigZoom} view={view} attackTargets={attackTargetNames} />
            <CardDetail view={view} extra={activePickerCards ?? viewer?.cards ?? NO_CARDS} sleeveOf={sleeveOf} attacking={attacking} blocking={blocking} />
          </div>
        );
      }}
    </Stage></TableLightScope></CardStyleFinishesContext.Provider></CardStyleContext.Provider></TokenArtContext.Provider></LandStyleContext.Provider>
  );
}

interface RowProps {
  sleeve: string;
  clickable: ReadonlySet<string>;
  selected: ReadonlySet<string>;
  attacking: ReadonlySet<string>;
  blocking: ReadonlySet<string>;
  targeting: boolean;
  onClick(id: string): void;
  onBatchSelect?(ids: readonly string[]): void;
  pending: string | null;
  onBlockDrop?(blockerId: string, attackerId: string): boolean;
  dropTargets?: ReadonlySet<string>;
  spreadStacks?: boolean;
}

/** "Smaller cards on the battlefield": rows cap their cards at this share of the usual size. */
const COMPACT_SCALE = 0.8;

const CARD_RATIO = 88 / 63;

/** Prominent frame around the battlefield of the player whose turn it is. */
function ActiveBoardFrame({ place }: { place: RowsPlacement }) {
  const top = Math.min(place.frontTop, place.backTop);
  const bottom = Math.max(
    place.frontTop + place.frontIdeal * CARD_RATIO,
    place.backTop + place.backIdeal * CARD_RATIO,
  );
  return (
    <div
      className={styles.activeBoard}
      style={{ left: place.left - 6, top: top - 6, width: place.width + 12, height: bottom - top + 12 }}
      aria-hidden="true"
    />
  );
}

/** One player's two rows of permanents. A crowded row shrinks its cards, then wraps, then overlaps them: never past its box. */
const Battlefield = memo(function Battlefield({ board, place, ...row }: RowProps & {
  board: PlayerBoard;
  place: RowsPlacement;
}) {
  const forward = board.isMe ? -1 : 1;
  const { left, width } = place;
  return (
    <>
      {board.player.isActive && <ActiveBoardFrame place={place} />}
      <Row groups={board.front} left={left} width={width} top={place.frontTop} ideal={place.frontIdeal} min={58} forward={forward} label="Creatures" flip={!board.isMe} {...row} />
      <Row groups={board.back} left={left} width={width} top={place.backTop} ideal={place.backIdeal} min={50} forward={forward} label="Lands & permanents" flip={!board.isMe} {...row} spreadStacks={false} />
    </>
  );
});

function Row({ groups, left, width, top, ideal, min, forward, label, flip, ...rest }: RowProps & {
  groups: PermanentGroup[];
  left: number;
  width: number;
  top: number;
  ideal: number;
  min: number;
  forward: 1 | -1;
  /** printed into the zone outline */
  label: string;
  /** the opponent's zones read from their side: label at the top edge */
  flip: boolean;
}) {
  const compact = useSettings((settings) => settings.settings.compactBoard);
  const height = ideal * (88 / 63);
  const spread = Boolean(rest.spreadStacks);
  const fit = useMemo(
    () => fitRow(groups, width - 24, height, compact ? Math.round(ideal * COMPACT_SCALE) : ideal, compact ? Math.round(min * COMPACT_SCALE) : min, spread),
    [groups, width, height, ideal, min, compact, spread],
  );
  const overlap = fit.gap < 0;
  const breaks = new Set(fit.breaks);
  return (
    <div
      className={[styles.row, flip ? styles.rowFlip : '', overlap ? styles.rowOverlap : ''].join(' ')}
      style={{ left, top, width, height, columnGap: overlap ? 0 : fit.gap, ['--overlap' as string]: overlap ? `${fit.gap}px` : undefined }}
      data-label={label}
    >
      {groups.map((group, index) => (
        <Fragment key={group.key}>
          {breaks.has(index) && <i className={styles.lineBreak} style={{ height: fit.lineGap }} aria-hidden="true" />}
          <PermanentStack group={group} width={fit.cardWidth} forward={forward} {...rest} />
        </Fragment>
      ))}
    </div>
  );
}

/** An opponent's half: their rows mirrored above the seam, their seat, piles and hidden hand. */
function isTeammate(me: PlayerView | undefined, other: PlayerView): boolean {
  if (!me || me.playerId === other.playerId) return false;
  const otherMeta = other as PlayerView & { isAlly?: boolean; team?: number };
  const meMeta = me as PlayerView & { team?: number };
  if (typeof otherMeta.isAlly === 'boolean') return otherMeta.isAlly;
  if (typeof meMeta.team === 'number' && typeof otherMeta.team === 'number') return meMeta.team === otherMeta.team;
  // Fallback for 2HG servers that omit team/isAlly on PlayerView.
  for (const obj of me.commandList ?? []) {
    const match = /^Two[- ]Headed Giant \((.+)\)$/i.exec((obj as CardView).name ?? '');
    if (match && other.name && match[1].trim().toLowerCase() === other.name.trim().toLowerCase()) return true;
  }
  return false;
}

function OpponentSide({ board, index, count, fieldSlot, sleeve, handCount, revealed, deciding, layout, commanders, commanderDamage, commanderDamageExpanded, outOfRange, isPartner, look, ...row }: RowProps & {
  layout: MatchLayout;
  look: PlayerLook | undefined;
  board: PlayerBoard;
  index: number;
  count: number;
  /** active battlefield column slot (null when an eliminated multiplayer opponent is collapsed off the board) */
  fieldSlot: { index: number; count: number } | null;
  handCount: number;
  /** cards revealed from this hand and still in it */
  revealed: CardView[];
  deciding: boolean;
  commanders: readonly CommanderStatus[];
  commanderDamage: readonly { name: string; amount: number }[];
  commanderDamageExpanded?: boolean;
  outOfRange: boolean;
  isPartner: boolean;
}) {
  const t = useT();
  const place = fieldSlot ? layout.them(fieldSlot.index, fieldSlot.count) : null;
  const player = board.player;
  const setHoveredDefender = useMatchUi((state) => state.setHoveredDefender);
  const onHoverDefender = useCallback((hovering: boolean) => {
    setHoveredDefender(hovering ? (player.playerId ?? null) : null);
  }, [setHoveredDefender, player.playerId]);
  // in tall layout plates sit across the top of each column, so a collapsed opponent hides its plate too
  const plateStyle = layout.tall
    ? (fieldSlot ? layout.theirPlate(fieldSlot.index, fieldSlot.count) : null)
    : layout.theirPlate(index, count);
  return (
    <>
      {place && <Battlefield board={board} sleeve={sleeve} place={place} {...row} />}
      {plateStyle && (
        <div className={[styles.theirPlate, count > 1 ? styles.seat : '', look?.pet && count === 1 ? styles.withPet : ''].join(' ')} style={plateStyle}>
          <PlayerPlate
            player={player}
            isMe={false}
            sleeve={sleeve}
            compact={count > 1}
            targetable={row.clickable.has(player.playerId!)}
            selected={row.selected.has(player.playerId!)}
            deciding={deciding}
            onClick={() => row.onClick(player.playerId!)}
            commanderDamage={commanderDamage}
            commanderDamageExpanded={commanderDamageExpanded}
            onHoverChange={count > 1 ? onHoverDefender : undefined}
            outOfRange={outOfRange}
            isPartner={isPartner}
            look={look}
          />
          {look?.pet && count === 1 && (
            <div className={styles.theirPet}>
              <PetSpot pet={look.pet} owner={player.name ?? ''} isMe={false} tier={look.petTier} style={look.petStyle} />
            </div>
          )}
          {count > 1 && (
            <div className={styles.theirMini}>
              <MiniPiles player={player} sleeve={sleeve} commanders={commanders} commandFrame={look?.commandFrame} />
            </div>
          )}
        </div>
      )}
      {count === 1 && (
        <div className={styles.theirPiles} style={layout.theirPiles}>
          <Piles player={player} sleeve={sleeve} isMe={false} commanders={commanders} commandFrame={look?.commandFrame} />
        </div>
      )}
      {place && fieldSlot && fieldSlot.count > 1 && !layout.tall && (
        <span
          className={[styles.seatName, isPartner ? styles.seatNamePartner : '', player.isActive ? styles.seatNameActive : ''].join(' ')}
          style={{ left: place.left + 8, top: Math.max(10, place.backTop - 38), maxWidth: place.width - 16 }}
          onPointerEnter={() => setHoveredDefender(player.playerId ?? null)}
          onPointerLeave={() => setHoveredDefender(null)}
          aria-hidden="true"
        >
          {player.name}{isPartner ? ` · ${t('match.plate.partner')}` : ''}
        </span>
      )}
      {fieldSlot && (
        <HiddenHand playerId={player.playerId!} count={handCount} revealed={revealed} sleeve={sleeve} left={layout.hiddenHandX(fieldSlot.index, fieldSlot.count)} />
      )}
    </>
  );
}

/** The backs of an opponent's hand peeking over the top edge; their spells fly out of it. */
function HiddenHand({ playerId, count, revealed, sleeve, left }: { playerId: string; count: number; revealed: CardView[]; sleeve: string; left: number }) {
  const ref = useRef<HTMLDivElement>(null);
  useFlipOrigin(`hand:${playerId}`, ref);
  const t = useT();
  const setZoom = useMatchUi((state) => state.setZoom);
  const shown = Math.min(count, 10);
  // cards revealed from this hand show face up, marked, in place of as many backs
  const faceUp = revealed.slice(0, shown);
  const label = `${count} cards in hand` + (faceUp.length > 0 ? `, revealed: ${faceUp.map((card) => card.displayName ?? card.name).join(', ')}` : '');
  return (
    <div ref={ref} className={styles.hiddenHand} style={{ left }} aria-label={label} role="img">
      {Array.from({ length: shown }, (_, i) => {
        const card = faceUp[i];
        return card ? (
          <div
            key={card.cardId ?? card.id ?? i}
            className={[styles.hiddenCard, styles.revealedCard].join(' ')}
            style={{ ['--i' as string]: i - (shown - 1) / 2 }}
            onPointerEnter={(event) => setZoom({ card, x: event.clientX, y: event.clientY, sleeve, anchor: event.currentTarget })}
            onPointerLeave={() => setZoom(null)}
          >
            <CardFace card={card} sleeve={sleeve} size="small" />
            <span className={styles.revealedMark}>{t('match.hand.revealed')}</span>
          </div>
        ) : (
          <div key={i} className={styles.hiddenCard} style={{ ['--i' as string]: i - (shown - 1) / 2 }}>
            <CardFace card={{}} hidden sleeve={sleeve} size="small" />
          </div>
        );
      })}
      {count > 0 && <span className={styles.handCount}>{count}</span>}
    </div>
  );
}

/** Asking to roll the game back to the start of this turn: only while holding priority (the server's rule). */
interface RollbackOption {
  ready: boolean;
  request(): void;
}

const CONFIRM = {
  concede: {
    title: 'Concede this game?',
    description: 'Your opponent wins this game. You can\'t undo it.',
    action: 'Concede',
  },
  leave: {
    title: 'Leave this match?',
    description: 'You concede this game and the rest of the match. You can\'t undo it.',
    action: 'Leave match',
  },
  fork: {
    title: 'Try this turn again?',
    description: 'A new game starts from the start of this turn, with the same cards in the same places and the same draws to come. You leave this one.',
    action: 'Start the turn again',
  },
  save: {
    title: 'Save and leave?',
    description: 'The game is kept as it was at the start of this turn. Resume it from Home whenever you like.',
    action: 'Save and leave',
  },
  rollback: {
    title: 'Go back to the start of this turn?',
    description: 'Every other player must agree; a game against the computer goes back at once.',
    action: 'Ask to go back',
  },
  rollbackAi: {
    title: 'Take back this turn?',
    description: 'The game goes back to the start of this turn at once. Against the computer you can take back as often as you like.',
    action: 'Take it back',
  },
  takeBack: {
    title: 'Take back this turn?',
    description: 'A new game starts from the start of this turn, with the same cards and the same draws to come. You get one take-back a Career game, and the game then pays half and counts for no quests.',
    action: 'Take it back',
  },
} as const;

function GameMenu({ gameId, currentTurn, commanderToggle, quests, practice, solo, careerAssists, vsAi, onSaved, canConcede, onConcede, onLeave, escapeBlocked = false, rollback }: {
  gameId: string;
  currentTurn?: number;
  /** Commander games: toggle commander damage chips across every seat */
  commanderToggle: { shown: boolean; toggle(): void } | null;
  /** playing (not watching or replaying) a game still running: the player's quests and what this game added */
  quests: boolean;
  /** a Career game against the computer, past the first turn: counted hints and one take-back, where the mode allows */
  careerAssists: boolean;
  /** every opponent is the computer */
  vsAi: boolean;
  /** a game against the computer only: the practice tools are on offer */
  practice: boolean;
  /** free play against the computer, past the first turn: advice, a fresh try at the turn, save and leave */
  solo: boolean;
  onSaved(): void;
  canConcede: boolean;
  onConcede(): void;
  onLeave(): void;
  /** an overlay, game log, or cancelable prompt owns Escape right now */
  escapeBlocked?: boolean;
  rollback: RollbackOption | null;
}) {
  // conceding gives up this game; leaving a game in progress gives up the whole match
  const [confirming, setConfirming] = useState<keyof typeof CONFIRM | null>(null);
  const t = useT();
  const sound = useSettings((state) => state.settings.sound);
  const updateSettings = useSettings((state) => state.update);
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const { settingsOpen, setSettingsOpen } = useShellUi();
  const [practiceOpen, setPracticeOpen] = useState(false);
  const [adviceOpen, setAdviceOpen] = useState(false);
  const [whatIfOpen, setWhatIfOpen] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const copy = confirming ? CONFIRM[confirming] : null;
  const assists = useSoloAssists(gameId, careerAssists).data;

  // Bubble phase so capture-phase Escape handlers (GameLog, ActionCluster, Overlays, Radix dialogs) always win first.
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || event.repeat || event.isComposing) return;
      if (isEditableEventTarget(event.target) || menuOpen || escapeBlocked || matchKeysBlocked()) return;
      event.preventDefault();
      setMenuOpen(true);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [menuOpen, escapeBlocked]);

  const run = (action: () => void) => {
    setMenuOpen(false);
    action();
  };
  const hasTools = Boolean(practice || (careerAssists && (assists?.hints || assists?.takeBack)) || solo || rollback);

  async function soloAction(choice: 'fork' | 'save' | 'takeBack') {
    try {
      if (choice === 'takeBack') {
        await tryTurnAgain(gameId, true);
        notify('Take back', 'A new game starts from the start of this turn.');
      } else if (choice === 'fork') {
        await tryTurnAgain(gameId);
        notify('Try again', 'A new game starts from the start of this turn.');
      } else {
        await saveAndLeave(gameId);
        notify('Saved', 'Resume the game from Home.');
        onSaved();
      }
    } catch (failure) {
      notify(choice === 'fork' ? 'Try again' : choice === 'takeBack' ? 'Take back' : 'Save', failure instanceof Error ? failure.message : String(failure), 'error');
    }
  }
  return (
    <div className={styles.menu}>
      <button
        type="button"
        className={styles.menuButton}
        aria-label="Game menu"
        aria-haspopup="dialog"
        aria-expanded={menuOpen}
        title="Match menu (Esc)"
        onClick={() => setMenuOpen(true)}
      >
        <Menu size={24} />
      </button>
      <Dialog open={menuOpen} onOpenChange={setMenuOpen} title={t('match.menu.title')} width="sm">
        <div className={styles.pauseMenu}>
          <Button variant="decision" size="lg" className={styles.pauseResume} onClick={() => setMenuOpen(false)}>
            {t('match.menu.resume')}
          </Button>
          {quests && <QuestTracker gameId={gameId} open={menuOpen} />}
          <div className={styles.pauseGroup}>
            <button type="button" className={styles.pauseAction} onClick={() => run(() => setSettingsOpen(true))}>
              Settings
            </button>
            <button type="button" className={styles.pauseAction} onClick={() => run(() => setShortcutsOpen(true))}>
              {t('match.shortcuts.title')}
            </button>
            <button type="button" className={styles.pauseAction} onClick={() => updateSettings({ sound: !sound })}>
              {t(sound ? 'match.menu.soundOn' : 'match.menu.soundOff')}
            </button>
            {commanderToggle && (
              <button type="button" className={styles.pauseAction} onClick={() => run(commanderToggle.toggle)}>
                {t(commanderToggle.shown ? 'match.menu.commanderDamageHide' : 'match.menu.commanderDamageShow')}
              </button>
            )}
          </div>
          {hasTools && (
            <>
              <hr className={styles.pauseDivider} />
              <div className={styles.pauseGroup}>
                {practice && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setPracticeOpen(true))}>
                    Practice tools
                  </button>
                )}
                {practice && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setAdviceOpen(true))}>
                    Ask the AI
                  </button>
                )}
                {careerAssists && assists?.hints && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setAdviceOpen(true))}>
                    Ask for a hint ({assists.hintsLeft ?? 0} left)
                  </button>
                )}
                {careerAssists && assists?.takeBack && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setConfirming('takeBack'))}>
                    Take back this turn
                  </button>
                )}
                {solo && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setConfirming('fork'))}>
                    Try this turn again
                  </button>
                )}
                {solo && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setWhatIfOpen(true))}>
                    Play an earlier turn…
                  </button>
                )}
                {solo && (
                  <button type="button" className={styles.pauseAction} onClick={() => run(() => setConfirming('save'))}>
                    Save and leave
                  </button>
                )}
                {rollback && (
                  <button
                    type="button"
                    className={styles.pauseAction}
                    disabled={!rollback.ready}
                    title={rollback.ready ? undefined : 'Available while you have priority'}
                    onClick={() => run(() => setConfirming(vsAi ? 'rollbackAi' : 'rollback'))}
                  >
                    {vsAi ? 'Take back this turn' : 'Request rollback to start of turn'}
                  </button>
                )}
              </div>
            </>
          )}
          <hr className={styles.pauseDivider} />
          <div className={styles.pauseGroup}>
            {canConcede && (
              <button type="button" className={[styles.pauseAction, styles.pauseDanger].join(' ')} onClick={() => run(() => setConfirming('concede'))}>
                Concede
              </button>
            )}
            <button type="button" className={styles.pauseAction} onClick={() => run(() => (canConcede ? setConfirming('leave') : onLeave()))}>
              Leave the game
            </button>
          </div>
        </div>
      </Dialog>
      <KeyboardShortcuts open={shortcutsOpen} onOpenChange={setShortcutsOpen} />
      <SettingsDialog open={settingsOpen} onOpenChange={setSettingsOpen} />
      {practice && <PracticeTools gameId={gameId} open={practiceOpen} onOpenChange={setPracticeOpen} />}
      {practice && <AdviceDialog gameId={gameId} open={adviceOpen} onOpenChange={setAdviceOpen} />}
      {solo && <WhatIfDialog gameId={gameId} open={whatIfOpen} onOpenChange={setWhatIfOpen} currentTurn={currentTurn} />}
      {careerAssists && !practice && (
        <AdviceDialog
          gameId={gameId}
          open={adviceOpen}
          onOpenChange={setAdviceOpen}
          counted={{ hintsLeft: assists?.hintsLeft ?? 0 }}
          onUsed={() => refreshAssists(gameId)}
        />
      )}
      <Dialog
        open={confirming !== null}
        onOpenChange={(open) => !open && setConfirming(null)}
        title={copy?.title ?? ''}
        description={copy?.description}
        width="sm"
        footer={(
          <>
            <Button variant="quiet" onClick={() => setConfirming(null)}>Keep playing</Button>
            <Button
              variant={confirming === 'concede' || confirming === 'leave' ? 'danger' : 'decision'}
              onClick={() => {
                const choice = confirming;
                setConfirming(null);
                if (choice === 'leave') onLeave();
                else if (choice === 'concede') onConcede();
                else if (choice === 'rollback' || choice === 'rollbackAi') rollback?.request();
                else if (choice === 'fork' || choice === 'save' || choice === 'takeBack') void soloAction(choice);
              }}
            >
              {copy?.action}
            </Button>
          </>
        )}
      >
        {null}
      </Dialog>
    </div>
  );
}
