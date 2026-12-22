package mage.player.ai;

import mage.MageObject;
import mage.abilities.Ability;
import mage.abilities.ActivatedAbility;
import mage.abilities.SpellAbility;
import mage.abilities.StaticAbility;
import mage.abilities.common.PassAbility;
import mage.abilities.effects.Effect;
import mage.abilities.effects.SearchEffect;
import mage.abilities.keyword.*;
import mage.cards.Cards;
import mage.choices.Choice;
import mage.constants.Outcome;
import mage.constants.RangeOfInfluence;
import mage.counters.CounterType;
import mage.filter.StaticFilters;
import mage.game.Game;
import mage.game.combat.Combat;
import mage.game.events.DamagePlayerEvent;
import mage.game.events.GameEvent;
import mage.game.permanent.Permanent;
import mage.game.stack.StackAbility;
import mage.game.stack.StackObject;
import mage.player.ai.mad.optimizers.TreeOptimizer;
import mage.player.ai.mad.optimizers.impl.*;
import mage.player.ai.score.GameStateEvaluator2;
import mage.player.ai.util.CombatInfo;
import mage.player.ai.util.CombatUtil;
import mage.players.Player;
import mage.target.Target;
import mage.target.TargetAmount;
import mage.target.TargetCard;
import mage.util.CardUtil;
import mage.util.RandomUtil;
import mage.util.ThreadUtils;
import mage.util.XmageThreadFactory;
import org.apache.log4j.Logger;

import java.util.*;
import java.util.concurrent.*;
import java.util.stream.Collectors;

/**
 * AI: server side bot with game simulations (mad bot, part of implementation)
 *
 * @author nantuko, JayDi85
 */
public class ComputerPlayer6 extends ComputerPlayer {

    private static final Logger logger = Logger.getLogger(ComputerPlayer6.class);

    // TODO: add and research maxNodes logs, is it good to increase from 5000 to 50000 for better results?
    // TODO: increase maxNodes due AI skill level like max depth?
    private static final int MAX_SIMULATED_NODES_PER_CALC = 5000;
    // nodes searched past the budget before it counts as an error (debug check, set low to find big calculations)
    private static final int MAX_SIMULATED_NODES_OVER_BUDGET = 100;
    // -Dxmage.ai.nodeScale scales every skill's node budget, e.g. 0.5 on a small server (fewer nodes, faster turns)
    private static final double NODE_SCALE = nodeScale();
    // a search waits this long for a free search thread before the AI gives up on it (-Dxmage.ai.queueWaitSecs,
    // default 15s); the wait doesn't count as think time, so AI players on a busy server don't lose their search
    private static final int MAX_SECONDS_WAITING_FOR_A_SEARCH_THREAD = queueWaitSecs();
    // the search stops itself at the think time and plays its best line; past it by this much it gets interrupted (a
    // single action that never finishes, such as an endless loop)
    private static final int EXTRA_SECONDS_BEFORE_INTERRUPT = 3;
    private static final long CANCEL_GRACE_MS = 300L;

    private static final SimulationPool SIMULATION_POOL = new SimulationPool(
            COMPUTER_MAX_THREADS_FOR_SIMULATIONS,
            Math.max(4, COMPUTER_MAX_THREADS_FOR_SIMULATIONS * 2),
            MAX_SECONDS_WAITING_FOR_A_SEARCH_THREAD * 1000L,
            CANCEL_GRACE_MS
    );

    private static int queueWaitSecs() {
        int secs = Integer.getInteger("xmage.ai.queueWaitSecs", 15);
        return Math.max(1, Math.min(120, secs));
    }
    protected int maxDepth;
    protected int maxNodes;
    protected int maxThinkTimeSecs;
    protected int rootScoreNoise; // see rootScoreNoiseForSkill
    // the running search's limits: the whole budget, and the share of it the current first action may use (see
    // simulatePriority); deadlines are System.nanoTime values, 0 for none
    private transient int searchNodeLimit;
    private transient long searchDeadline;
    private transient long searchEndsAt;
    protected LinkedList<Ability> actions = new LinkedList<>();
    protected Combat combat;
    protected int currentScore;
    protected transient SimulationNode2 root; // the last search tree: game copies, never saved with the game
    List<Permanent> attackersList = new ArrayList<>();
    List<Permanent> attackersToCheck = new ArrayList<>();

    protected Set<String> actionCache;

    // Loop guard (#231). A loop that leaves the board a little better each time scores better on every search, so the
    // AI used to repeat it forever (Blade of the Bloodchief + Basking Broodscale: equip a Spawn, pay with that Spawn).
    // Each ability (same source, same rule) may be used this many times a turn, and the AI takes at most this many
    // actions a turn in all. Real turns stay far below both.
    static final int MAX_SAME_ACTION_PER_TURN = 20;
    static final int MAX_ACTIONS_PER_TURN = 100;
    private transient Map<String, Integer> actionsThisTurn;
    private transient int actionsThisTurnTotal;
    private transient int actionsTurnNum = -1;

    private static final List<TreeOptimizer> optimizers = new ArrayList<>();
    protected int lastLoggedTurn = 0; // for debug logs: mark start of the turn
    protected static final String BLANKS = "...............................................";

    static {
        optimizers.add(new WrongCodeUsageOptimizer());
        optimizers.add(new LevelUpOptimizer());
        optimizers.add(new EquipOptimizer());
        optimizers.add(new DiscardCardOptimizer());
        optimizers.add(new OutcomeOptimizer());
        optimizers.add(new SameCardInHandOptimizer());
    }

    public ComputerPlayer6(String name, RangeOfInfluence range, int skill) {
        this(name, range, skill, UUID.randomUUID());
    }

    /**
     * An AI with a chosen id, to think from another player's seat in a copy of the game (see MadAdvisor)
     */
    protected ComputerPlayer6(String name, RangeOfInfluence range, int skill, UUID id) {
        super(name, range, id);
        if (skill < 4) {
            maxDepth = 4; // TODO: can be increased to support better calculations? (example = 8, skill * 2)
        } else {
            maxDepth = skill;
        }
        maxThinkTimeSecs = maxThinkTimeSecsForSkill(skill);
        maxNodes = maxNodesForSkill(skill);
        rootScoreNoise = rootScoreNoiseForSkill(skill);
        this.actionCache = new HashSet<>();
    }

    /**
     * It was skill * 3, up to 30 seconds a decision for Expert, several times a turn. The search now splits its time
     * between its options and stops in time with its best line (see simulatePriority), so a few seconds are enough.
     */
    static int maxThinkTimeSecsForSkill(int skill) {
        return Math.max(1, Math.min(skill * 3, 3 + skill / 2));
    }

    /**
     * Skills below 4 search as deep as skill 4 but misjudge their options on purpose (see rootScoreNoiseForSkill), so a
     * full node budget mostly buys them CPU time: they get a smaller one.
     */
    static int maxNodesForSkill(int skill) {
        int nodes = skill <= 2 ? 2000 : skill == 3 ? 3500 : MAX_SIMULATED_NODES_PER_CALC;
        return Math.max(100, (int) Math.round(nodes * NODE_SCALE));
    }

    private static double nodeScale() {
        try {
            double scale = Double.parseDouble(System.getProperty("xmage.ai.nodeScale", "1"));
            return scale > 0 && scale <= 10 ? scale : 1;
        } catch (NumberFormatException e) {
            return 1;
        }
    }

    /**
     * Skills below 4 all search 4 actions deep, so think time alone barely separated them (measured: skill 1 played
     * as well as skill 4). Instead the lower skills misjudge their own options: each first action they could take
     * gets a random error of up to this many score points before the best one is picked (a creature on the
     * battlefield is worth roughly 1000 points), so they often take a decent line instead of the best one. Skill 4
     * and above search exactly as before. Calibrated for Career's Apprentice tier, see career/CALIBRATION.md.
     */
    static int rootScoreNoiseForSkill(int skill) {
        if (skill <= 1) {
            return 2500;
        } else if (skill == 2) {
            return 1500;
        } else if (skill == 3) {
            return 700;
        }
        return 0;
    }

    public ComputerPlayer6(final ComputerPlayer6 player) {
        super(player);
        this.maxDepth = player.maxDepth;
        this.maxNodes = player.maxNodes;
        this.maxThinkTimeSecs = player.maxThinkTimeSecs;
        this.rootScoreNoise = player.rootScoreNoise;
        this.currentScore = player.currentScore;
        if (player.combat != null) {
            this.combat = player.combat.copy();
        }
        this.actions.addAll(player.actions);
        this.actionCache = player.actionCache;
        if (player.actionsThisTurn != null) {
            this.actionsThisTurn = new HashMap<>(player.actionsThisTurn);
        }
        this.actionsThisTurnTotal = player.actionsThisTurnTotal;
        this.actionsTurnNum = player.actionsTurnNum;
    }

    private static boolean countsAsAction(Ability ability) {
        return !(ability instanceof PassAbility) && !ability.isManaAbility();
    }

    private static String actionKey(Ability ability) {
        return ability.getSourceId() + "|" + ability.getRule();
    }

    /**
     * Whether the loop guard forbids this action now: the same ability was used too often this turn, or the AI took
     * too many actions this turn. Read only, so the search threads can call it.
     */
    protected boolean isActionOverTurnLimit(Game game, Ability ability) {
        if (!countsAsAction(ability) || actionsThisTurn == null || actionsTurnNum != game.getTurnNum()) {
            return false;
        }
        return actionsThisTurnTotal >= MAX_ACTIONS_PER_TURN
                || actionsThisTurn.getOrDefault(actionKey(ability), 0) >= MAX_SAME_ACTION_PER_TURN;
    }

    private void countAction(Game game, Ability ability) {
        if (!countsAsAction(ability)) {
            return;
        }
        if (actionsThisTurn == null || actionsTurnNum != game.getTurnNum()) {
            actionsThisTurn = new HashMap<>();
            actionsThisTurnTotal = 0;
            actionsTurnNum = game.getTurnNum();
        }
        actionsThisTurn.merge(actionKey(ability), 1, Integer::sum);
        actionsThisTurnTotal++;
    }

    /**
     * Change simulation timeout - used for AI stability tests only
     */
    public void setMaxThinkTimeSecs(int maxThinkTimeSecs) {
        this.maxThinkTimeSecs = maxThinkTimeSecs;
    }

    @Override
    public ComputerPlayer6 copy() {
        return new ComputerPlayer6(this);
    }

    protected void printBattlefieldScore(Game game, String info) {
        if (logger.isInfoEnabled()) {
            logger.info("");
            logger.info("=================== " + info + ", turn " + game.getTurnNum() + ", " + game.getPlayer(game.getPriorityPlayerId()).getName() + " ===================");
            logger.info("[Stack]: " + game.getStack());
            printBattlefieldScore(game, playerId);
            for (UUID opponentId : game.getOpponents(playerId)) {
                printBattlefieldScore(game, opponentId);
            }
        }
    }

    protected void printBattlefieldScore(Game game, UUID playerId) {
        // hand
        Player player = game.getPlayer(playerId);
        GameStateEvaluator2.PlayerEvaluateScore score = GameStateEvaluator2.evaluate(playerId, game);
        logger.info(new StringBuilder("[").append(game.getPlayer(playerId).getName()).append("]")
                .append(", life = ").append(player.getLife())
                .append(", score = ").append(score.getTotalScore())
                .append(" (").append(score.getPlayerInfoFull()).append(")")
                .toString());
        String cardsInfo = player.getHand().getCards(game).stream()
                .map(card -> card.getName() + ":" + GameStateEvaluator2.HAND_CARD_SCORE) // TODO: add card score here after implement
                .collect(Collectors.joining("; "));
        StringBuilder sb = new StringBuilder("-> Hand: [")
                .append(cardsInfo)
                .append("]");
        logger.info(sb.toString());

        // battlefield
        sb.setLength(0);
        String ownPermanentsInfo = game.getBattlefield().getAllPermanents().stream()
                .filter(p -> p.isOwnedBy(player.getId()))
                .map(p -> p.getName()
                        + (p.isTapped() ? ",tapped" : "")
                        + (p.isAttacking() ? ",attacking" : "")
                        + (p.getBlocking() > 0 ? ",blocking" : "")
                        + ":" + GameStateEvaluator2.evaluatePermanent(p, game, true))
                .collect(Collectors.joining("; "));
        sb.append("-> Permanents: [").append(ownPermanentsInfo).append("]");
        logger.info(sb.toString());
    }

    protected void act(Game game) {
        if (actions == null
                || actions.isEmpty()) {
            pass(game);
        } else {
            boolean usedStack = false;
            boolean acted = false;
            while (actions.peek() != null) {
                Ability ability = actions.poll();
                if (isActionOverTurnLimit(game, ability)) {
                    // loop guard: drop the rest of this chain too, it was planned with this action in it
                    logger.info(String.format("===> SKIPPED ACTION for %s (used too often this turn): %s",
                            getName(), getAbilityAndSourceInfo(game, ability, false)));
                    actions.clear();
                    break;
                }
                countAction(game, ability);
                acted = true;
                // example: ===> SELECTED ACTION for PlayerA: Play Swamp
                logger.info(String.format("===> SELECTED ACTION for %s: %s",
                        getName(),
                        getAbilityAndSourceInfo(game, ability, true)
                ));
                if (!ability.getTargets().isEmpty()) {
                    for (Target target : ability.getTargets()) {
                        // A simulated pick made for another player (e.g. Mogg Assassin) must be cleared so the real
                        // target controller chooses when activateAbility runs.
                        if (target.getTargetController() != null && !target.getTargetController().equals(this.playerId)) {
                            target.clearChosen();
                            continue;
                        }
                        for (UUID id : target.getTargets()) {
                            target.updateTarget(id, game);
                            if (!target.isNotTarget()) {
                                game.addSimultaneousEvent(GameEvent.getEvent(GameEvent.EventType.TARGETED, id, ability, ability.getControllerId()));
                            }
                        }
                    }
                }
                this.activateAbility((ActivatedAbility) ability, game);
                if (ability.isUsesStack()) {
                    usedStack = true;
                }
            }
            if (usedStack || !acted) {
                pass(game);
            }
        }
    }

    protected int addActions(SimulationNode2 node, int depth, int alpha, int beta) {
        boolean stepFinished = false;
        int val;
        if (logger.isTraceEnabled()
                && node != null
                && node.getAbilities() != null
                && !node.getAbilities().toString().equals("[Pass]")) {
            logger.trace("Add Action [" + depth + "] " + node.getAbilities().toString() + "  a: " + alpha + " b: " + beta);
        }
        Game game = node.getGame();
        if (!COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS && Thread.currentThread().isInterrupted()) {
            logger.debug("AI game sim interrupted by timeout");
            return GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
        }
        // Condition to stop deeper simulation
        if (node.getSearchNodes() > searchNodeLimit + MAX_SIMULATED_NODES_OVER_BUDGET) {
            // how-to fix: make sure you are disabled debug mode by COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS = false
            throw new IllegalStateException("AI ERROR: too much nodes (possible actions)");
        }
        if (depth <= 0
                || outOfBudget(node)
                || game.checkIfGameIsOver()) {
            val = GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
            if (logger.isTraceEnabled()) {
                StringBuilder sb = new StringBuilder("Add Actions -- reached end state  <").append(val).append('>');
                SimulationNode2 logNode = node;
                do {
                    sb.append(new StringBuilder(" <- [" + logNode.getDepth() + ']' + (logNode.getAbilities() != null ? logNode.getAbilities().toString() : "[empty]")));
                    logNode = logNode.getParent();
                } while ((logNode.getParent() != null));
                logger.trace(sb);
            }
        } else if (!node.getChildren().isEmpty()) {
            if (logger.isDebugEnabled()) {
                StringBuilder sb = new StringBuilder("Add Action [").append(depth)
                        .append("] -- something added children ")
                        .append(node.getAbilities() != null ? node.getAbilities().toString() : "null")
                        .append(" added children: ").append(node.getChildren().size()).append(" (");
                for (SimulationNode2 logNode : node.getChildren()) {
                    sb.append(logNode.getAbilities() != null ? logNode.getAbilities().toString() : "null").append(", ");
                }
                sb.append(')');
                logger.debug(sb);
            }
            val = minimaxAB(node, depth - 1, alpha, beta);
        } else {
            logger.trace("Add Action -- alpha: " + alpha + " beta: " + beta + " depth:" + depth + " step:" + game.getTurnStepType() + " for player:" + game.getPlayer(game.getActivePlayerId()).getName());
            if (allPassed(game)) {
                if (!game.getStack().isEmpty()) {
                    resolve(node, depth, game);
                } else {
                    stepFinished = true;
                }
            }

            if (game.checkIfGameIsOver()) {
                val = GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
            } else if (stepFinished) {
                logger.debug("Step finished");
                int testScore = GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
                if (game.isActivePlayer(playerId)) {
                    if (testScore < currentScore) {
                        // if score at end of step is worse than original score don't check further
                        //logger.debug("Add Action -- abandoning check, no immediate benefit");
                        val = testScore;
                    } else {
                        val = GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
                    }
                } else {
                    val = GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
                }
            } else if (!node.getChildren().isEmpty()) {
                if (logger.isDebugEnabled()) {
                    StringBuilder sb = new StringBuilder("Add Action [").append(depth)
                            .append("] -- trigger ")
                            .append(node.getAbilities() != null ? node.getAbilities().toString() : "null")
                            .append(" added children: ").append(node.getChildren().size()).append(" (");
                    for (SimulationNode2 logNode : node.getChildren()) {
                        sb.append(logNode.getAbilities() != null ? logNode.getAbilities().toString() : "null").append(", ");
                    }
                    sb.append(')');
                    logger.debug(sb);
                }
                val = minimaxAB(node, depth - 1, alpha, beta);
            } else {
                val = simulatePriority(node, game, depth, alpha, beta);
            }
        }
        node.setScore(val);
        logger.trace("returning -- score: " + val + " depth:" + depth + " step:" + game.getTurnStepType() + " for player:" + game.getPlayer(node.getPlayerId()).getName());
        return val;

    }

    protected boolean getNextAction(Game game) {
        if (root != null
                && !root.children.isEmpty()) {
            SimulationNode2 test = root;
            root = root.children.get(0);
            while (!root.children.isEmpty()
                    && !root.playerId.equals(playerId)) {
                test = root;
                root = root.children.get(0);
            }
            logger.trace("Sim getNextAction -- game value:" + game.getState().getValue(true) + " test value:" + test.gameValue);
            if (root.playerId.equals(playerId)
                    && root.abilities != null
                    && game.getState().getValue(true).hashCode() == test.gameValue) {
                logger.info("simulating -- continuing previous actions chain");
                actions = new LinkedList<>(root.abilities);
                combat = root.combat;
                return true;
            } else {
                if (root.abilities == null || root.abilities.isEmpty()) {
                    logger.info("simulating -- need re-calculation (no more actions)");
                } else if (game.getState().getValue(true).hashCode() != test.gameValue) {
                    logger.info("simulating -- need re-calculation (game state changed between actions)");
                } else if (!root.playerId.equals(playerId)) {
                    // TODO: need research, why need playerId and why it taken from stack objects as controller
                    logger.info("simulating -- need re-calculation (active controller changed)");
                } else {
                    logger.info("simulating -- need re-calculation (unknown reason)");
                }
                return false;
            }
        }
        return false;
    }

    protected int minimaxAB(SimulationNode2 node, int depth, int alpha, int beta) {
        logger.trace("Sim minimaxAB [" + depth + "] -- a: " + alpha + " b: " + beta + " <" + (node != null ? node.getScore() : "null") + '>');
        UUID currentPlayerId = node.getGame().getPlayerList().get();
        SimulationNode2 bestChild = null;
        for (SimulationNode2 child : node.getChildren()) {
            Combat _combat = child.getCombat();
            if (alpha >= beta) {
                break;
            }
            if (node.getSearchNodes() > searchNodeLimit + MAX_SIMULATED_NODES_OVER_BUDGET) {
                throw new IllegalStateException("AI ERROR: too much nodes (possible actions)");
            }
            if (outOfBudget(node)) {
                break;
            }
            int val = addActions(child, depth - 1, alpha, beta);
            if (!currentPlayerId.equals(playerId)) {
                if (val < beta) {
                    beta = val;
                    bestChild = child;
                    if (node.getCombat() == null) {
                        node.setCombat(_combat);
                        bestChild.setCombat(_combat);
                    }
                }
                // no need to check other actions
                if (val == GameStateEvaluator2.LOSE_GAME_SCORE) {
                    logger.debug("lose - break");
                    break;
                }
            } else {
                if (val > alpha) {
                    alpha = val;
                    bestChild = child;
                    if (node.getCombat() == null) {
                        node.setCombat(_combat);
                        bestChild.setCombat(_combat);
                    }
                }
                // no need to check other actions
                if (val == GameStateEvaluator2.WIN_GAME_SCORE) {
                    logger.debug("win - break");
                    break;
                }
            }
        }
        node.children.clear();
        if (bestChild != null) {
            node.children.add(bestChild);
        }
        if (!currentPlayerId.equals(playerId)) {
            return beta;
        } else {
            return alpha;
        }
    }

    protected SearchEffect getSearchEffect(StackAbility ability) {
        for (Effect effect : ability.getEffects()) {
            if (effect instanceof SearchEffect) {
                return (SearchEffect) effect;
            }
        }
        return null;
    }

    protected void resolve(SimulationNode2 node, int depth, Game game) {
        StackObject stackObject = game.getStack().getFirstOrNull();
        if (stackObject == null) {
            throw new IllegalStateException("Catch empty stack on resolve (something wrong with sim code)");
        }
        if (stackObject instanceof StackAbility) {
            // AI hint for search effects (calc all possible cards for best score)
            SearchEffect effect = getSearchEffect((StackAbility) stackObject);
            if (effect != null
                    && stackObject.getControllerId().equals(playerId)) {
                Target target = effect.getTarget();
                if (!target.isChoiceCompleted(getId(), (StackAbility) stackObject, game, null)) {
                    for (UUID targetId : target.possibleTargets(stackObject.getControllerId(), stackObject.getStackAbility(), game)) {
                        Game sim = game.createSimulationForAI();
                        StackAbility newAbility = (StackAbility) stackObject.copy();
                        SearchEffect newEffect = getSearchEffect(newAbility);
                        newEffect.getTarget().addTarget(targetId, newAbility, sim);
                        sim.getStack().push(sim, newAbility);
                        SimulationNode2 newNode = new SimulationNode2(node, sim, depth, stackObject.getControllerId());
                        node.children.add(newNode);
                        newNode.getTargets().add(targetId);
                        logger.trace("Sim search -- node#: " + newNode.getSearchNodes() + " for player: " + sim.getPlayer(stackObject.getControllerId()).getName());
                    }
                    return;
                }
            }
        }
        stackObject.resolve(game);
        if (stackObject instanceof StackAbility) {
            game.getStack().remove(stackObject, game);
        }
        game.applyEffects();
        game.getPlayers().resetPassed();
        game.getPlayerList().setCurrent(game.getActivePlayerId());
    }

    /**
     * Base call for simulation of AI actions
     *
     * @return
     */
    protected Integer addActionsTimed() {
        // TODO: all actions added and calculated one by one,
        //  multithreading do not supported here
        // run new game simulation in parallel thread
        // the search draws its random numbers (the low skills' misjudgement) from the game's generator, so a seeded
        // game's AI thinks the same way every time
        java.util.Random searchRandom = RandomUtil.childForOtherThread();
        long[] searchCpu = {-1};
        long searchStart = System.nanoTime();
        boolean interrupted = false;
        try {
            int maxSeconds = maxThinkTimeSecs + EXTRA_SECONDS_BEFORE_INTERRUPT;
            if (COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS) {
                maxSeconds = 3600;
            }
            logger.debug("maxThink: " + maxSeconds + " seconds ");
            SimulationPool.Result<Integer> result = SIMULATION_POOL.run(() -> {
                long cpuStart = SearchStats.ENABLED ? THREAD_MX.getCurrentThreadCpuTime() : 0;
                try {
                    searchNodeLimit = maxNodes;
                    searchEndsAt = COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS ? 0 : deadlineIn(System.nanoTime(), maxThinkTimeSecs * 1_000_000_000L);
                    searchDeadline = searchEndsAt;
                    return RandomUtil.withRandom(searchRandom, () -> addActions(root, maxDepth, Integer.MIN_VALUE, Integer.MAX_VALUE));
                } finally {
                    if (SearchStats.ENABLED) {
                        searchCpu[0] = THREAD_MX.getCurrentThreadCpuTime() - cpuStart;
                    }
                }
            }, maxSeconds * 1000L);

            if (result.getStatus() == SimulationPool.Status.OK) {
                Integer res = result.getValue();
                if (res != null) {
                    return res;
                }
            } else if (result.getStatus() == SimulationPool.Status.QUEUE_TIMEOUT) {
                interrupted = true;
                logger.warn(String.format("AI search timed out waiting %ds for a free search thread (%s) - player: %s",
                        MAX_SECONDS_WAITING_FOR_A_SEARCH_THREAD, result.getPoolSummary(), getName()));
            } else {
                interrupted = true;
                // AI thinks too long
                // how-to fix: look at stack info - it can contain bad ability with infinite choose dialog
                logger.warn("");
                logger.warn("AI player thinks too long (report it to github):");
                logger.warn(" - player: " + getName());
                logger.warn(" - pool: " + result.getPoolSummary());
                logger.warn(" - battlefield size: " + root.game.getBattlefield().getAllPermanents().size());
                logger.warn(" - stack: " + root.game.getStack());
                logger.warn(" - game: " + root.game);
                if (result.isWedged()) {
                    logger.warn(" - wedged worker thread did not stop after interrupt (" + result.getWedgedThreadName() + "):\n"
                            + SimulationPool.formatStackTrace(result.getWedgedStackTrace(), 25));
                }
                printFreezeNode(root);
                logger.warn("");
            }
        } catch (InterruptedException e) {
            interrupted = true;
            Thread.currentThread().interrupt();
        } catch (ExecutionException e) {
            // game error
            logger.error("AI player catch game error in simulation - " + getName() + " - " + root.game + ": " + e, e);
            // real games: must catch and log
            // unit tests: must raise again for fast fail
            if (this.isTestMode() && this.isFastFailInTestMode()) {
                throw new IllegalStateException("One of the simulated games raise the error: " + e, e);
            }
        } catch (Throwable e) {
            // ?
            logger.error("AI simulation catch unknown error: " + e, e);
        } finally {
            if (SearchStats.ENABLED) {
                recordSearch(System.nanoTime() - searchStart, searchCpu[0], interrupted);
            }
        }
        //TODO: timeout handling
        return 0;
    }

    private static final java.lang.management.ThreadMXBean THREAD_MX = java.lang.management.ManagementFactory.getThreadMXBean();

    /** the last search, recorded by priority once the whole decision is timed */
    protected SearchStats.Search lastSearch;

    private void recordSearch(long wallNanos, long cpuNanos, boolean interrupted) {
        Game game = root.game;
        boolean deadline = searchEndsAt != 0 && System.nanoTime() - searchEndsAt > 0;
        lastSearch = new SearchStats.Search(
                String.valueOf(game.getOptions().seed), getName(), game.getTurnNum(),
                game.getTurnStepType() == null ? "" : game.getTurnStepType().toString(),
                wallNanos, wallNanos, cpuNanos, root.getSearchNodes(), root.children.size(),
                game.getBattlefield().getAllPermanents().size(), getHand().size(), deadline, interrupted);
    }

    private static long deadlineIn(long now, long nanos) {
        long deadline = now + nanos;
        return deadline == 0 ? 1 : deadline; // 0 means no deadline
    }

    /**
     * Whether the search must stop going deeper: it has used its share of nodes or of the think time.
     */
    private boolean outOfBudget(SimulationNode2 node) {
        return node.getSearchNodes() > searchNodeLimit
                || (searchDeadline != 0 && System.nanoTime() - searchDeadline > 0);
    }

    private void printFreezeNode(SimulationNode2 root) {
        // print simple tree - there are possible multiple child nodes, but ignore it - same for abilities
        List<String> chain = new ArrayList<>();
        SimulationNode2 node = root;
        while (node != null) {
            if (node.abilities != null && !node.abilities.isEmpty()) {
                Ability ability = node.abilities.get(0);
                String sourceInfo = CardUtil.getSourceIdName(node.game, ability);
                chain.add(String.format("%s: %s",
                        (sourceInfo.isEmpty() ? "unknown" : sourceInfo),
                        ability
                ));
            }
            node = node.children == null || node.children.isEmpty() ? null : node.children.get(0);
        }
        logger.warn("Possible freeze chain:");
        if (root != null && chain.isEmpty()) {
            logger.warn(" - unknown use case (too many possible targets?)"); // maybe can't finish any calc, maybe related to target options
        }
        chain.forEach(s -> {
            logger.warn(" - " + s);
        });
    }

    protected int simulatePriority(SimulationNode2 node, Game game, int depth, int alpha, int beta) {
        if (!COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS && Thread.currentThread().isInterrupted()) {
            logger.debug("AI game sim interrupted by timeout");
            return GameStateEvaluator2.evaluate(playerId, game).getTotalScore();
        }
        node.setGameValue(game.getState().getValue(true).hashCode());
        SimulatedPlayer2 currentPlayer = (SimulatedPlayer2) game.getPlayer(game.getPlayerList().get());
        SimulationNode2 bestNode = null;
        List<Ability> allActions = currentPlayer.simulatePriority(game);
        if (node.getParent() == null && currentPlayer.getId().equals(playerId)) {
            // loop guard: what the AI may not do anymore this turn isn't worth a search
            allActions.removeIf(action -> isActionOverTurnLimit(game, action));
        }
        optimize(game, allActions);
        int startedScore = GameStateEvaluator2.evaluate(this.getId(), node.getGame()).getTotalScore();
        if (logger.isInfoEnabled()
                && !allActions.isEmpty()
                && depth == maxDepth) {
            logger.info(String.format("POSSIBLE ACTION CHAINS for %s (%d, started score: %d)%s",
                    getName(),
                    allActions.size(),
                    startedScore,
                    (actions.isEmpty() ? "" : ":")
            ));
            for (int i = 0; i < allActions.size(); i++) {
                // print possible actions with detailed targets
                Ability possibleAbility = allActions.get(i);
                logger.info(String.format("-> #%d (%s)", i + 1, getAbilityAndSourceInfo(game, possibleAbility, true)));
            }
        }
        int actionNumber = 0;
        int bestValSubNodes = Integer.MIN_VALUE;
        // the first actions split the budget: each gets an even share of the nodes and time left, and what one leaves
        // unused goes to those after it. The whole budget went to the first few once, and the rest were never looked at
        boolean shareBudget = depth == maxDepth && node.getParent() == null;
        for (Ability action : allActions) {
            actionNumber++;
            if (!COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS && Thread.currentThread().isInterrupted()) {
                logger.info("Sim Prio [" + depth + "] -- interrupted");
                break;
            }
            if (shareBudget) {
                int actionsLeft = allActions.size() - actionNumber + 1;
                searchNodeLimit = node.getSearchNodes() + Math.max(1, (maxNodes - node.getSearchNodes()) / actionsLeft);
                long now = System.nanoTime();
                searchDeadline = searchEndsAt == 0 ? 0 : deadlineIn(now, Math.max(0, searchEndsAt - now) / actionsLeft);
            }
            Game sim = game.createSimulationForAI();
            if (!(action instanceof StaticAbility) //for MorphAbility, etc
                    && sim.getPlayer(currentPlayer.getId()).activateAbility((ActivatedAbility) action.copy(), sim)) {
                sim.applyEffects();
                if (checkForRepeatedAction(sim, node, action, currentPlayer.getId())) {
                    logger.debug("Sim Prio [" + depth + "] -- repeated action: " + action);
                    continue;
                }
                if (!sim.checkIfGameIsOver()
                        && (action.isUsesStack() || action instanceof PassAbility)) {
                    // skip priority for opponents before stack resolve
                    UUID nextPlayerId = sim.getPlayerList().get();
                    int passes = 0;
                    int maxPasses = Math.max(1, sim.getPlayerList().size()) + 1;
                    do {
                        if (!COMPUTER_DISABLE_TIMEOUT_IN_GAME_SIMULATIONS && Thread.currentThread().isInterrupted()) {
                            break;
                        }
                        Player nextPlayer = nextPlayerId != null ? sim.getPlayer(nextPlayerId) : null;
                        if (nextPlayer != null) {
                            nextPlayer.pass(sim);
                        }
                        nextPlayerId = sim.getPlayerList().getNext();
                        passes++;
                    } while (nextPlayerId != null && !Objects.equals(nextPlayerId, this.getId()) && passes < maxPasses);
                }
                SimulationNode2 newNode = new SimulationNode2(node, sim, action, depth, currentPlayer.getId());
                sim.checkStateAndTriggered();
                int finalScore;
                if (action instanceof PassAbility && sim.getStack().isEmpty()) {
                    // no more next actions, it's a final score
                    finalScore = GameStateEvaluator2.evaluate(this.getId(), sim).getTotalScore();
                } else {
                    // resolve current action and calc all next actions to find best score (return max possible score)
                    finalScore = addActions(newNode, depth - 1, alpha, beta);
                }
                logger.debug("Sim Prio " + BLANKS.substring(0, 2 + (maxDepth - depth) * 3) + '[' + depth + "]#" + actionNumber + " <" + finalScore + "> - (" + action + ") ");

                // Hints on data:
                // * node - started game with executed command (pay and put on stack)
                // * newNode - resolved game with resolved command (resolve stack)
                // * node.children - rewrites to store only best tree (e.g. contains only final data)
                // * node.score - rewrites to store max score (e.g. contains only final data)
                if (logger.isInfoEnabled()
                        && depth >= maxDepth) {
                    // show final calculated score and best actions chain from it
                    List<SimulationNode2> fullChain = new ArrayList<>();
                    fullChain.add(newNode);
                    SimulationNode2 finalNode = newNode;
                    while (!finalNode.getChildren().isEmpty()) {
                        finalNode = finalNode.getChildren().get(0);
                        fullChain.add(finalNode);
                    }

                    // example: Sim Prio [6] #1 <diff -19, +4444> (Lightning Bolt [aa5]: Cast Lightning Bolt -> Balduvian Bears [c49])
                    // total
                    logger.info(String.format("Sim Prio [%d] #%d <total score diff %s (from %s to %s)>",
                            depth,
                            actionNumber,
                            printDiffScore(finalScore - startedScore),
                            printDiffScore(startedScore),
                            printDiffScore(finalScore)
                    ));

                    // details
                    for (int chainIndex = 0; chainIndex < fullChain.size(); chainIndex++) {
                        SimulationNode2 currentNode = fullChain.get(chainIndex);
                        SimulationNode2 prevNode;
                        if (chainIndex == 0) {
                            prevNode = node;
                        } else {
                            prevNode = fullChain.get(chainIndex - 1);
                        }

                        int currentScore = GameStateEvaluator2.evaluate(this.getId(), currentNode.getGame()).getTotalScore();
                        int prevScore = GameStateEvaluator2.evaluate(this.getId(), prevNode.getGame()).getTotalScore();

                        if (currentNode.getAbilities() != null) {
                            // ON PRIORITY

                            // runtime check
                            if (currentNode.getAbilities().size() != 1) {
                                throw new IllegalStateException("AI's simulated game must contains only one selected action, but found: " + currentNode.getAbilities());
                            }
                            if (!currentNode.getTargets().isEmpty() || !currentNode.getChoices().isEmpty()) {
                                throw new IllegalStateException("WTF, simulated abilities with targets/choices");
                            }
                            logger.info(String.format("Sim Prio [%d] -> next action: [%d]<diff %s> (%s)",
                                    depth,
                                    currentNode.getDepth(),
                                    printDiffScore(currentScore - prevScore),
                                    getAbilityAndSourceInfo(currentNode.getGame(), currentNode.getAbilities().get(0), true)
                            ));
                        } else if (!currentNode.getTargets().isEmpty()) {
                            // ON TARGETS
                            String targetsInfo = currentNode.getTargets()
                                    .stream()
                                    .map(id -> {
                                        Player player = game.getPlayer(id);
                                        if (player != null) {
                                            return player.getName();
                                        }
                                        MageObject object = game.getObject(id);
                                        if (object != null) {
                                            return object.getIdName();
                                        }
                                        return "unknown";
                                    })
                                    .collect(Collectors.joining(", "));
                            logger.info(String.format("Sim Prio [%d] -> with possible choices: [%d]<diff %s> (%s)",
                                    depth,
                                    currentNode.getDepth(),
                                    printDiffScore(currentScore - prevScore),
                                    targetsInfo)
                            );
                        } else if (!currentNode.getChoices().isEmpty()) {
                            // ON CHOICES
                            String choicesInfo = String.join(", ", currentNode.getChoices());
                            logger.info(String.format("Sim Prio [%d] -> with possible choices (must not see that code): [%d]<diff %s> (%s)",
                                    depth,
                                    currentNode.getDepth(),
                                    printDiffScore(currentScore - prevScore),
                                    choicesInfo)
                            );
                        } else {
                            logger.info(String.format("Sim Prio [%d] -> with do nothing: [%d]<diff %s>",
                                    depth,
                                    currentNode.getDepth(),
                                    printDiffScore(currentScore - prevScore))
                            );
                        }
                    }
                }

                if (currentPlayer.getId().equals(playerId)) {
                    if (finalScore > bestValSubNodes) {
                        bestValSubNodes = finalScore;
                    }
                    if (depth == maxDepth
                            && action instanceof PassAbility) {
                        finalScore = finalScore - PASSIVITY_PENALTY; // passivity penalty
                    }
                    if (depth == maxDepth
                            && rootScoreNoise > 0
                            && finalScore != GameStateEvaluator2.WIN_GAME_SCORE
                            && finalScore != GameStateEvaluator2.LOSE_GAME_SCORE) {
                        // weaker skills misjudge their options (never a won or lost game, those stay exact)
                        finalScore += RandomUtil.nextInt(2 * rootScoreNoise + 1) - rootScoreNoise;
                    }
                    if (finalScore > alpha
                            || (depth == maxDepth
                            && finalScore == alpha
                            && RandomUtil.nextBoolean())) { // Adding random for equal value to get change sometimes
                        alpha = finalScore;
                        bestNode = newNode;
                        bestNode.setScore(finalScore);
                        if (!newNode.getChildren().isEmpty()) {
                            // TODO: wtf, must review all code to remove shared objects
                            bestNode.setCombat(newNode.getChildren().get(0).getCombat());
                        }

                        // keep only best node
                        if (depth == maxDepth) {
                            logger.info("Sim Prio [" + depth + "] -* BEST actions chain so far: <final score " + bestNode.getScore() + ">");
                            node.children.clear();
                            node.children.add(bestNode);
                            node.setScore(bestNode.getScore());
                        }
                    }

                    // no need to check other actions
                    if (finalScore == GameStateEvaluator2.WIN_GAME_SCORE) {
                        logger.debug("Sim Prio -- win - break");
                        break;
                    }
                } else {
                    if (finalScore < beta) {
                        beta = finalScore;
                        bestNode = newNode;
                        bestNode.setScore(finalScore);
                        if (!newNode.getChildren().isEmpty()) {
                            bestNode.setCombat(newNode.getChildren().get(0).getCombat());
                        }
                    }

                    // no need to check other actions
                    if (finalScore == GameStateEvaluator2.LOSE_GAME_SCORE) {
                        logger.debug("Sim Prio -- lose - break");
                        break;
                    }
                }
                if (alpha >= beta) {
                    break;
                }
                if (node.getSearchNodes() > searchNodeLimit + MAX_SIMULATED_NODES_OVER_BUDGET) {
                    throw new IllegalStateException("AI ERROR: too many nodes (possible actions)");
                }
                if (shareBudget ? node.getSearchNodes() > maxNodes : outOfBudget(node)) {
                    logger.debug("Sim Prio -- reached end-state");
                    break;
                }
            }
        } // end of for (allActions)
        if (shareBudget) {
            searchNodeLimit = maxNodes;
            searchDeadline = searchEndsAt;
        }

        if (depth == maxDepth) {
            // TODO: buggy? Why it ended with depth limit 6 on one Pass action?!
            logger.info("Sim Prio [" + depth + "] ## Ended due max actions chain depth limit (" + maxDepth + ") -- Nodes calculated: " + node.getSearchNodes());
        }
        if (bestNode != null) {
            node.children.clear();
            node.children.add(bestNode);
            node.setScore(bestNode.getScore());
            if (logger.isTraceEnabled()
                    && !bestNode.getAbilities().toString().equals("[Pass]")) {
                logger.trace(new StringBuilder("Sim Prio [").append(depth).append("] -- Set after (depth=").append(depth).append(")  <").append(bestNode.getScore()).append("> ").append(bestNode.getAbilities().toString()).toString());
            }
        }

        if (currentPlayer.getId().equals(playerId)) {
            return bestValSubNodes;
        } else {
            return beta;
        }
    }

    protected String getAbilityAndSourceInfo(Game game, Ability ability, boolean showTargets) {
        // ability
        MageObject sourceObject = ability.getSourceObject(game);
        String abilityInfo = (sourceObject == null ? "" : sourceObject.getIdName() + ": ") + CardUtil.substring(ability.toString(), 30, "...");

        // modes
        List<String> modesInfo = new ArrayList<>();
        String modesInfoStr = "";
        if (ability.isModal()) {
            ability.getModes().getSelectedModes().forEach(mode -> {
                modesInfo.add(String.format("mode: %s", CardUtil.substring(ability.getModes().get(mode).toString(), 20, "...")));
            });
            modesInfoStr = "modes " + ability.getModes().getSelectedModes().size() + ": " + String.join(", ", modesInfo);
        }

        // targets
        String targetsInfo = "";
        if (showTargets) {
            List<String> allTargetsInfo = new ArrayList<>();
            ability.getAllSelectedTargets().forEach(target -> {
                target.getTargets().forEach(selectedId -> {
                    String xInfo = "";
                    if (target instanceof TargetAmount) {
                        xInfo = "x" + target.getTargetAmount(selectedId) + " ";
                    }

                    String targetInfo = null;
                    Player player = game.getPlayer(selectedId);
                    if (player != null) {
                        targetInfo = player.getName();
                    }
                    if (targetInfo == null) {
                        MageObject object = game.getObject(selectedId);
                        if (object != null) {
                            targetInfo = object.getIdName();
                        }
                    }
                    if (targetInfo == null) {
                        StackObject stackObject = game.getState().getStack().getStackObject(selectedId);
                        if (stackObject != null) {
                            targetInfo = CardUtil.substring(stackObject.toString(), 20, "...");
                        }
                    }
                    if (targetInfo == null) {
                        targetInfo = "unknown";
                    }
                    allTargetsInfo.add(xInfo + targetInfo);
                });
            });
            targetsInfo = String.join(" + ", allTargetsInfo);
        }
        return abilityInfo + (targetsInfo.isEmpty() ? "" : " -> " + targetsInfo) + (modesInfoStr.isEmpty() ? "" : " (" + modesInfoStr + ")");
    }

    private String printDiffScore(int score) {
        if (score >= 0) {
            return "+" + score;
        } else {
            return "" + score;
        }
    }

    /**
     * Various AI optimizations for actions.
     *
     * @param game
     * @param allActions
     */
    protected void optimize(Game game, List<Ability> allActions) {
        for (TreeOptimizer optimizer : optimizers) {
            optimizer.optimize(game, allActions);
        }
        Collections.sort(allActions, new Comparator<Ability>() {
            @Override
            public int compare(Ability ability1, Ability ability2) {
                String rule1 = ability1.toString();
                String rule2 = ability2.toString();

                // pass
                boolean pass1 = rule1.startsWith("Pass");
                boolean pass2 = rule2.startsWith("Pass");
                if (pass1 != pass2) {
                    if (pass1) {
                        return 1;
                    } else {
                        return -1;
                    }
                }

                // play
                boolean play1 = rule1.startsWith("Play");
                boolean play2 = rule2.startsWith("Play");
                if (play1 != play2) {
                    if (play1) {
                        return -1;
                    } else {
                        return 1;
                    }
                }

                // cast
                boolean cast1 = rule1.startsWith("Cast");
                boolean cast2 = rule2.startsWith("Cast");
                if (cast1 != cast2) {
                    if (cast1) {
                        return -1;
                    } else {
                        return 1;
                    }
                }

                // default
                return ability1.getRule().compareTo(ability2.getRule());
            }
        });
    }

    protected boolean allPassed(Game game) {
        for (Player player : game.getPlayers().values()) {
            if (!player.isPassed()
                    && player.isInGame()) {
                return false;
            }
        }
        return true;
    }

    @Override
    public boolean choose(Outcome outcome, Choice choice, Game game) {
        // TODO: implement choices simulation?
        return super.choose(outcome, choice, game);
    }

    @Override
    public boolean chooseTarget(Outcome outcome, Cards cards, TargetCard target, Ability source, Game game) {
        // cast/activate ability uses targets simulation
        // resolve ability can call choose dialogs and do not use simulation, TODO: implement it here?
        return super.chooseTarget(outcome, cards, target, source, game);
    }

    @Override
    public boolean choose(Outcome outcome, Cards cards, TargetCard target, Ability source, Game game) {
        // cast/activate ability uses targets simulation
        // resolve ability can call choose dialogs and do not use simulation, TODO: implement it here?
        return super.choose(outcome, cards, target, source, game);
    }

    private void declareBlockers(Game game, UUID activePlayerId) {
        game.fireEvent(new GameEvent(GameEvent.EventType.DECLARE_BLOCKERS_STEP_PRE, null, null, activePlayerId));
        if (!game.replaceEvent(GameEvent.getEvent(GameEvent.EventType.DECLARING_BLOCKERS, activePlayerId, activePlayerId))) {
            List<Permanent> attackers = getAttackers(game);
            if (attackers == null) {
                return;
            }

            List<Permanent> possibleBlockers = super.getAvailableBlockers(game);
            possibleBlockers = filterOutNonblocking(game, attackers, possibleBlockers);
            if (possibleBlockers.isEmpty()) {
                return;
            }

            attackers = filterOutUnblockable(game, attackers, possibleBlockers);
            if (attackers.isEmpty()) {
                return;
            }

            CombatUtil.sortByPower(attackers, false); // most powerfull go to first

            CombatInfo combatInfo = CombatUtil.blockWithGoodTrade2(game, attackers, possibleBlockers, playerId);
            Player player = game.getPlayer(playerId);

            boolean blocked = false;
            for (Map.Entry<Permanent, List<Permanent>> entry : combatInfo.getCombat().entrySet()) {
                UUID attackerId = entry.getKey().getId();
                List<Permanent> blockers = entry.getValue();
                if (blockers != null) {
                    for (Permanent blocker : blockers) {
                        // TODO: buggy or miss on multi blocker requirements?!
                        player.declareBlocker(player.getId(), blocker.getId(), attackerId, game);
                        blocked = true;
                    }
                }
            }
            if (blocked) {
                game.getPlayers().resetPassed();
            }
        }
    }

    /** the game state key a personality is kept under, with the player's id (Career's opponents, S042) */
    public static final String PERSONALITY_KEY = "ai.personality.";

    /**
     * A personality's leanings, each -100 to 100: aggression sends attackers that would only trade, risk sends ones
     * that could die for nothing, and patience keeps the weakest back as blockers while the defender can strike back.
     * Without a personality the attack is the plain safe one.
     */
    private void applyPersonality(Game game, List<Permanent> attackers, List<Permanent> blockers, Player defender) {
        Object value = game.getState().getValue(PERSONALITY_KEY + playerId);
        if (!(value instanceof Map)) {
            return;
        }
        Map<?, ?> leanings = (Map<?, ?>) value;
        int aggression = leaning(leanings, "aggression");
        int risk = leaning(leanings, "risk");
        int patience = leaning(leanings, "patience");
        for (Permanent attacker : attackers) {
            if (attackersToCheck.contains(attacker) || attacker.getPower().getValue() <= 0) {
                continue;
            }
            int chance = trades(attacker, blockers) ? aggression : risk / 2;
            if (chance > 0 && RandomUtil.nextInt(100) < chance) {
                attackersToCheck.add(attacker);
            }
        }
        int hold = patience / 40;
        boolean pressure = defender.getAvailableAttackers(game).stream().anyMatch(creature -> creature.getPower().getValue() > 0);
        if (hold > 0 && pressure && attackersToCheck.size() > 1) {
            attackersToCheck.sort(java.util.Comparator.comparingInt(attacker -> attacker.getPower().getValue()));
            for (int i = 0; i < hold && attackersToCheck.size() > 1; i++) {
                attackersToCheck.remove(0);
            }
        }
    }

    private static int leaning(Map<?, ?> leanings, String name) {
        Object value = leanings.get(name);
        return value instanceof Number ? Math.max(-100, Math.min(100, ((Number) value).intValue())) : 0;
    }

    /** whether every blocker that could kill the attacker dies to it too */
    private static boolean trades(Permanent attacker, List<Permanent> blockers) {
        for (Permanent blocker : blockers) {
            boolean dies = blocker.getPower().getValue() >= attacker.getToughness().getValue();
            boolean kills = attacker.getPower().getValue() >= blocker.getToughness().getValue();
            if (dies && !kills) {
                return false;
            }
        }
        return true;
    }

    private List<Permanent> filterOutNonblocking(Game game, List<Permanent> attackers, List<Permanent> blockers) {
        List<Permanent> blockersLeft = new ArrayList<>();
        for (Permanent blocker : blockers) {
            for (Permanent attacker : attackers) {
                if (blocker.canBlock(attacker.getId(), game)) {
                    blockersLeft.add(blocker);
                    break;
                }
            }
        }
        return blockersLeft;
    }

    private List<Permanent> filterOutUnblockable(Game game, List<Permanent> attackers, List<Permanent> blockers) {
        List<Permanent> attackersLeft = new ArrayList<>();
        for (Permanent attacker : attackers) {
            if (CombatUtil.canBeBlocked(game, attacker, blockers)) {
                attackersLeft.add(attacker);
            }
        }
        return attackersLeft;
    }

    /**
     * Creatures that can attack the defender, without those whose combat damage would all be prevented (e.g. by
     * Dovin, Hand of Control): like a 0 power creature, attacking with them only taps them (#199).
     */
    private List<Permanent> getUsefulAttackers(Game game, UUID defenderId) {
        List<Permanent> attackers = super.getAvailableAttackers(defenderId, game);
        attackers.removeIf(attacker -> isCombatDamagePrevented(game, attacker, defenderId));
        return attackers;
    }

    private static boolean isCombatDamagePrevented(Game game, Permanent attacker, UUID defenderId) {
        DamagePlayerEvent event = new DamagePlayerEvent(defenderId, attacker.getId(), defenderId,
                Math.max(1, attacker.getPower().getValue()), true, true);
        return game.getContinuousEffects().isAllDamagePrevented(event, game);
    }

    private List<Permanent> getAttackers(Game game) {
        Set<UUID> attackersUUID = game.getCombat().getAttackers();
        if (attackersUUID.isEmpty()) {
            return null;
        }

        List<Permanent> attackers = new ArrayList<>();
        for (UUID attackerId : attackersUUID) {
            Permanent permanent = game.getPermanent(attackerId);
            attackers.add(permanent);
        }
        return attackers;
    }

    /**
     * Choose attackers based on static information. That means that AI won't
     * look to the future as it was before, but just choose attackers based on
     * current state of the game. This is worse, but at least it is easier to
     * implement and won't lead to the case when AI doesn't do anything -
     * neither attack nor block.
     *
     * @param game
     * @param activePlayerId
     */
    private void declareAttackers(Game game, UUID activePlayerId) {
        attackersToCheck.clear();
        attackersList.clear();
        game.fireEvent(new GameEvent(GameEvent.EventType.DECLARE_ATTACKERS_STEP_PRE, null, null, activePlayerId));
        if (!game.replaceEvent(GameEvent.getEvent(GameEvent.EventType.DECLARING_ATTACKERS, activePlayerId, activePlayerId))) {
            Player attackingPlayer = game.getPlayer(activePlayerId);

            // Order opponents by Commander/pod threat so multiplayer AI focuses the biggest threat (or killable target)
            List<UUID> orderedOpponents = orderOpponentsByThreat(game, playerId);

            // check alpha strike first (all in attack to kill a player)
            for (UUID defenderId : orderedOpponents) {
                Player defender = game.getPlayer(defenderId);
                if (defender == null || !defender.isInGame()) {
                    continue;
                }

                attackersList = getUsefulAttackers(game, defenderId);
                if (attackersList.isEmpty()) {
                    continue;
                }
                List<Permanent> possibleBlockers = defender.getAvailableBlockers(game);
                List<Permanent> killers = CombatUtil.canKillOpponent(game, attackersList, possibleBlockers, defender);
                if (!killers.isEmpty()) {
                    for (Permanent attacker : killers) {
                        attackingPlayer.declareAttacker(attacker.getId(), defenderId, game, false);
                    }
                    return;
                }
            }

            // TODO: add game simulations here to find best attackers/blockers combination

            // find safe attackers (can't be killed by blockers)
            for (UUID defenderId : orderedOpponents) {
                Player defender = game.getPlayer(defenderId);
                if (defender == null || !defender.isInGame()) {
                    continue;
                }
                attackersToCheck.clear();
                attackersList = getUsefulAttackers(game, defenderId);
                attackersList.removeIf(Permanent::isAttacking);
                if (attackersList.isEmpty()) {
                    continue;
                }
                List<Permanent> possibleBlockers = defender.getAvailableBlockers(game);

                // The AI will now attack more sanely.  Simple, but good enough for now.
                // The sim minmax does not work at the moment.
                boolean safeToAttack;
                CombatEvaluator eval = new CombatEvaluator();

                for (Permanent attacker : attackersList) {
                    safeToAttack = true;
                    int attackerValue = eval.evaluate(attacker, game);
                    for (Permanent blocker : possibleBlockers) {
                        int blockerValue = eval.evaluate(blocker, game);

                        // blocker can kill attacker
                        if (attacker.getPower().getValue() <= blocker.getToughness().getValue()
                                && attacker.getToughness().getValue() <= blocker.getPower().getValue()) {
                            safeToAttack = false;
                        }

                        // attacker and blocker have the same P/T, check their overall value
                        if (attacker.getToughness().getValue() == blocker.getPower().getValue()
                                && attacker.getPower().getValue() == blocker.getToughness().getValue()) {
                            if (attackerValue > blockerValue
                                    || blocker.getAbilities().containsKey(FirstStrikeAbility.getInstance().getId())
                                    || blocker.getAbilities().containsKey(DoubleStrikeAbility.getInstance().getId())
                                    || blocker.getAbilities().contains(new ExaltedAbility())
                                    || blocker.getAbilities().containsKey(DeathtouchAbility.getInstance().getId())
                                    || blocker.getAbilities().containsKey(IndestructibleAbility.getInstance().getId())
                                    || !attacker.getAbilities().containsKey(FirstStrikeAbility.getInstance().getId())
                                    || !attacker.getAbilities().containsKey(DoubleStrikeAbility.getInstance().getId())
                                    || !attacker.getAbilities().contains(new ExaltedAbility())) {
                                safeToAttack = false;
                            }
                        }

                        // attacker can kill by deathtouch
                        if (attacker.getAbilities().containsKey(DeathtouchAbility.getInstance().getId())
                                || attacker.getAbilities().containsKey(IndestructibleAbility.getInstance().getId())) {
                            safeToAttack = true;
                        }

                        // attacker has flying and blocker has neither flying nor reach
                        if (attacker.getAbilities().containsKey(FlyingAbility.getInstance().getId())
                                && !blocker.getAbilities().containsKey(FlyingAbility.getInstance().getId())
                                && !blocker.getAbilities().containsKey(ReachAbility.getInstance().getId())) {
                            safeToAttack = true;
                        }

                        // if any check fails, move on to the next possible attacker
                        if (!safeToAttack) {
                            break;
                        }
                    }

                    // 0 power, don't bother attacking
                    if (attacker.getPower().getValue() == 0) {
                        safeToAttack = false;
                    }

                    // add attacker to the next list of all attackers that can safely attack
                    if (safeToAttack) {
                        attackersToCheck.add(attacker);
                    }
                }

                applyPersonality(game, attackersList, possibleBlockers, defender);

                // find possible target for attack (priority: planeswalker -> battle -> player)
                int totalPowerOfAttackers = 0;
                int usedPowerOfAttackers = 0;
                for (Permanent attacker : attackersToCheck) {
                    totalPowerOfAttackers += attacker.getPower().getValue();
                }

                // TRY ATTACK PLANESWALKER + BATTLE
                List<Permanent> possiblePermanentDefenders = new ArrayList<>();
                // planeswalker first priority
                game.getBattlefield().getActivePermanents(StaticFilters.FILTER_PERMANENT_PLANESWALKER, activePlayerId, game)
                        .stream()
                        .filter(p -> p.canBeAttacked(null, defenderId, game))
                        .forEach(possiblePermanentDefenders::add);
                // battle second priority
                game.getBattlefield().getActivePermanents(StaticFilters.FILTER_PERMANENT_BATTLE, activePlayerId, game)
                        .stream()
                        .filter(p -> p.canBeAttacked(null, defenderId, game))
                        .forEach(possiblePermanentDefenders::add);

                for (Permanent permanentDefender : possiblePermanentDefenders) {
                    if (usedPowerOfAttackers >= totalPowerOfAttackers) {
                        break;
                    }
                    int currentCounters;
                    if (permanentDefender.isPlaneswalker(game)) {
                        currentCounters = permanentDefender.getCounters(game).getCount(CounterType.LOYALTY);
                    } else if (permanentDefender.isBattle(game)) {
                        currentCounters = permanentDefender.getCounters(game).getCount(CounterType.DEFENSE);
                    } else {
                        // impossible error (SBA must remove all planeswalkers/battles with 0 counters before declare attackers)
                        throw new IllegalStateException("AI: can't find counters for defending permanent " + permanentDefender.getName(), new Throwable());
                    }

                    // attack anyway (for kill or damage)
                    // TODO: add attackers optimization here (1 powerfull + min number of additional permanents,
                    //  current code uses random/etb order)
                    for (Permanent attackingPermanent : attackersToCheck) {
                        if (attackingPermanent.isAttacking()) {
                            // already used for another target
                            continue;
                        }
                        attackingPlayer.declareAttacker(attackingPermanent.getId(), permanentDefender.getId(), game, true);
                        currentCounters -= attackingPermanent.getPower().getValue();
                        usedPowerOfAttackers += attackingPermanent.getPower().getValue();
                        if (currentCounters <= 0) {
                            break;
                        }
                    }
                }

                // TRY ATTACK PLAYER
                // any remaining attackers go for the player
                for (Permanent attackingPermanent : attackersToCheck) {
                    if (attackingPermanent.isAttacking()) {
                        continue;
                    }
                    attackingPlayer.declareAttacker(attackingPermanent.getId(), defenderId, game, true);
                }
            }
        }
    }

    /**
     * Ranks living opponents for multiplayer / Commander pod targeting: prioritizes the archenemy (strongest board,
     * commander on battlefield, highest life, commander damage pressure against us) and open boards.
     */
    private List<UUID> orderOpponentsByThreat(Game game, UUID myId) {
        List<UUID> opponents = new ArrayList<>(game.getOpponents(myId, true));
        Object myTeam = game.getState().getValue("career.thg.team." + myId);
        if (myTeam != null) {
            opponents.removeIf(oppId -> myTeam.equals(game.getState().getValue("career.thg.team." + oppId)));
        }
        if (opponents.size() <= 1) {
            return opponents;
        }
        Map<UUID, Integer> threat = new HashMap<>();
        for (UUID oppId : opponents) {
            Player opp = game.getPlayer(oppId);
            if (opp == null || !opp.isInGame()) {
                threat.put(oppId, Integer.MIN_VALUE);
                continue;
            }
            int score = opp.getLife() * 4 + opp.getHand().size() * 15;
            Set<UUID> oppCommanders = game.getCommandersIds(opp, mage.constants.CommanderCardType.COMMANDER_OR_OATHBREAKER, false);
            for (Permanent perm : game.getBattlefield().getAllActivePermanents(oppId)) {
                if (perm.isCreature(game)) {
                    score += perm.getPower().getValue() * 12 + perm.getToughness().getValue() * 4;
                } else if (perm.isPlaneswalker(game)) {
                    score += 60;
                } else if (!perm.isLand(game)) {
                    score += 15;
                }
                if (oppCommanders.contains(perm.getId())) {
                    score += 80;
                }
            }
            // Account for commander damage this opponent has already dealt to us
            for (UUID cmdId : oppCommanders) {
                mage.watchers.common.CommanderInfoWatcher watcher =
                        game.getState().getWatcher(mage.watchers.common.CommanderInfoWatcher.class, cmdId);
                if (watcher != null) {
                    score += watcher.getDamageToPlayer().getOrDefault(myId, 0) * 14;
                }
            }
            // Prefer open players slightly when threats are comparable so attacks connect
            int blockers = opp.getAvailableBlockers(game).size();
            score -= blockers * 12;
            threat.put(oppId, score);
        }
        opponents.sort((a, b) -> Integer.compare(threat.getOrDefault(b, 0), threat.getOrDefault(a, 0)));
        return opponents;
    }

    @Override
    protected boolean preferManaOverPhyrexianLife() {
        return true;
    }

    @Override
    public void selectAttackers(Game game, UUID attackingPlayerId) {
        logger.debug("selectAttackers");
        declareAttackers(game, playerId);
    }

    @Override
    public void selectBlockers(Ability source, Game game, UUID defendingPlayerId) {
        logger.debug("selectBlockers");
        declareBlockers(game, playerId);
    }

    /**
     * Copies game and replaces all players in copy with simulated players
     *
     * @param game
     * @return a new game object with simulated players
     */
    protected Game createSimulation(Game game) {
        Game sim = game.createSimulationForAI();
        for (Player oldPlayer : sim.getState().getPlayers().values()) {
            // replace original player by simulated player and find result (execute/resolve current action)
            SimulatedPlayer2 simPlayer = new SimulatedPlayer2(oldPlayer, oldPlayer.getId().equals(playerId));
            sim.getState().getPlayers().put(oldPlayer.getId(), simPlayer);
        }
        return sim;
    }

    private boolean checkForRepeatedAction(Game sim, SimulationNode2 node, Ability action, UUID playerId) {
        // pass or casting two times a spell multiple times on hand is ok
        if (action instanceof PassAbility || action instanceof SpellAbility || action.isManaAbility()) {
            return false;
        }
        int newVal = GameStateEvaluator2.evaluate(playerId, sim).getTotalScore();
        SimulationNode2 test = node.getParent();
        while (test != null) {
            if (test.getPlayerId().equals(playerId)) {
                if (test.getAbilities() != null && test.getAbilities().size() == 1) {
                    if (action.toString().equals(test.getAbilities().get(0).toString())) {
                        if (test.getParent() != null) {
                            Game prevGame = node.getGame();
                            if (prevGame != null) {
                                int oldVal = GameStateEvaluator2.evaluate(playerId, prevGame).getTotalScore();
                                if (oldVal >= newVal) {
                                    return true;
                                }
                            }
                        }
                    }
                }
            }
            test = test.getParent();
        }
        return false;
    }

    @Override
    public void cleanUpOnMatchEnd() {
        root = null;
        super.cleanUpOnMatchEnd();
    }

}
