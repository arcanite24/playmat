package mage.player.ai.util;

import mage.abilities.Ability;
import mage.abilities.common.SimpleStaticAbility;
import mage.abilities.keyword.DeathtouchAbility;
import mage.abilities.keyword.DoubleStrikeAbility;
import mage.abilities.keyword.InfectAbility;
import mage.abilities.keyword.TrampleAbility;
import mage.constants.CommanderCardType;
import mage.counters.CounterType;
import mage.game.Game;
import mage.game.SimulationInterruptedException;
import mage.game.combat.Combat;
import mage.game.combat.CombatGroup;
import mage.game.events.GameEvent;
import mage.game.permanent.Permanent;
import mage.game.permanent.PermanentToken;
import mage.game.turn.CombatDamageStep;
import mage.game.turn.EndOfCombatStep;
import mage.game.turn.Step;
import mage.player.ai.CombatEvaluator;
import mage.player.ai.score.GameStateEvaluator2;
import mage.players.Player;
import mage.watchers.common.CommanderInfoWatcher;
import org.apache.log4j.Logger;

import java.util.*;

/**
 * Base helper methods for combat.
 *
 * @author noxx
 */
public final class CombatUtil {

    private static final List<Permanent> emptyList = Collections.unmodifiableList(new ArrayList<>());

    private static final Logger log = Logger.getLogger(CombatUtil.class);

    private CombatUtil() {
    }

    public static List<Permanent> canKillOpponent(Game game, List<Permanent> attackersList, List<Permanent> blockersList,
                                                  Player defender) {
        List<Permanent> blockableAttackers = new ArrayList<>(attackersList);
        List<Permanent> unblockableAttackers = new ArrayList<>();
        for (Permanent attacker : attackersList) {
            if (!canBeBlocked(game, attacker, blockersList)) {
                unblockableAttackers.add(attacker);
                blockableAttackers.remove(attacker);
            }
        }

        sortByPower(blockableAttackers, false); // most powerfull go to first

        // imagine that most powerful will be blocked as 1-vs-1
        List<Permanent> attackersThatWontBeBlocked = new ArrayList<>(blockableAttackers);
        for (int i = 0; (i < blockersList.size() && i < blockableAttackers.size()); i++) {
            attackersThatWontBeBlocked.remove(blockableAttackers.get(i));
        }
        attackersThatWontBeBlocked.addAll(unblockableAttackers);

        // now count if it is possible to win the game by this attack using unblockable attackers and
        // those attackers that won't be blocked for sure (as player will block other creatures)
        if (sumDamage(attackersThatWontBeBlocked, defender) >= defender.getLife() && defender.isLifeTotalCanChange()
                && defender.canLose(game) && defender.getLife() > 0) {
            blockableAttackers.addAll(unblockableAttackers);
            return blockableAttackers;
        }

        if (sumPoisonDamage(attackersThatWontBeBlocked, defender) >= 10 - defender.getCountersCount(CounterType.POISON)) {
            blockableAttackers.addAll(unblockableAttackers);
            return blockableAttackers;
        }

        return emptyList;
    }

    /**
     * Checks that attacker can be blocked by any blocker from the list.
     *
     * @param game         Game
     * @param attacker     Attacker to check
     * @param blockersList Blockers to try to block the attacker with.
     * @return true if attacker can be blocked by any blocker
     */
    public static boolean canBeBlocked(Game game, Permanent attacker, List<Permanent> blockersList) {
        for (Permanent blocker : blockersList) {
            if (blocker.canBlock(attacker.getId(), game)) {
                return true;
            }
        }
        return false;
    }

    public static void sortByPower(List<Permanent> permanents, final boolean ascending) {
        permanents.sort(Comparator.comparingInt(p -> p.getPower().getValue()));
        if (!ascending) {
            Collections.reverse(permanents);
        }
    }

    public static Permanent getWorstCreature(List<Permanent>... lists) {
        for (List<Permanent> list : lists) {
            if (!list.isEmpty()) {
                list.sort(Comparator.comparingInt(p -> p.getPower().getValue()));
                return list.get(0);
            }
        }
        return null;
    }

    public static void removeWorstCreature(Permanent permanent, List<Permanent>... lists) {
        for (List<Permanent> list : lists) {
            if (!list.isEmpty()) {
                list.remove(permanent);
            }
        }
    }

    private static int sumDamage(List<Permanent> attackersThatWontBeBlocked, Player defender) {
        int damage = 0;
        for (Permanent attacker : attackersThatWontBeBlocked) {
            if (!attacker.getAbilities().contains(InfectAbility.getInstance())) {
                damage += attacker.getPower().getValue();
                if (attacker.getAbilities().contains(DoubleStrikeAbility.getInstance())) {
                    damage += attacker.getPower().getValue();
                }
            }
        }
        return damage;
    }

    private static int sumPoisonDamage(List<Permanent> attackersThatWontBeBlocked, Player defender) {
        int damage = 0;
        for (Permanent attacker : attackersThatWontBeBlocked) {
            if (attacker.getAbilities().contains(InfectAbility.getInstance())) {
                damage += attacker.getPower().getValue();
                if (attacker.getAbilities().contains(DoubleStrikeAbility.getInstance())) {
                    damage += attacker.getPower().getValue();
                }
            }
        }
        return damage;
    }

    public static void handleExalted() {
    }

    /**
     * Determines what blockers from the list can block the attacker
     *
     * @param game         Game
     * @param attacker     Attacker to check
     * @param blockersList Blockers to try to block the attacker with.
     * @return true if attacker can be blocked by any blocker
     */
    public static List<Permanent> getPossibleBlockers(Game game, Permanent attacker, List<Permanent> blockersList) {
        List<Permanent> canBlock = new ArrayList<>();
        for (Permanent blocker : blockersList) {
            if (blocker.canBlock(attacker.getId(), game)) {
                canBlock.add(blocker);
            }
        }
        return canBlock;
    }

    /**
     * AI related code, find better block combination for attackers
     */
    public static CombatInfo blockWithGoodTrade2(Game game, List<Permanent> attackers, List<Permanent> blockers) {
        UUID defenderId = game.getCombat().getDefenders().isEmpty()
                ? null
                : game.getCombat().getDefenders().iterator().next();
        return blockWithGoodTrade2(game, attackers, blockers, defenderId);
    }

    public static CombatInfo blockWithGoodTrade2(Game game, List<Permanent> attackers, List<Permanent> blockers, UUID defenderId) {
        UUID attackerId = game.getCombat().getAttackingPlayerId();
        if (attackerId == null || defenderId == null) {
            return new CombatInfo();
        }

        // TODO: implement full game simulations of all possible combinations (e.g. multiblockers support)

        CombatInfo combatInfo = new CombatInfo();
        for (Permanent attacker : attackers) {
            // simple combat simulation (1 vs 1)
            List<Permanent> allBlockers = getPossibleBlockers(game, attacker, blockers);
            List<SurviveInfo> blockerStats = getBlockersThatWillSurvive2(game, attackerId, defenderId, attacker, allBlockers);
            Map<Permanent, Integer> blockingDiffScore = new HashMap<>();
            Map<Permanent, Integer> nonBlockingDiffScore = new HashMap<>();
            blockerStats.forEach(s -> {
                blockingDiffScore.put(s.getBlocker(), s.getDiffBlockingScore());
                nonBlockingDiffScore.put(s.getBlocker(), s.getDiffNonblockingScore());
            });

            // split blockers by usage priority
            List<Permanent> survivedAndKillBlocker = new ArrayList<>();
            List<Permanent> survivedBlockers = new ArrayList<>();
            List<Permanent> diedBlockers = new ArrayList<>();
            blockerStats.forEach(stats -> {
                if (stats.isAttackerDied() && !stats.isBlockerDied()) {
                    survivedAndKillBlocker.add(stats.getBlocker());
                } else if (!stats.isBlockerDied()) {
                    survivedBlockers.add(stats.getBlocker());
                } else {
                    diedBlockers.add(stats.getBlocker());
                }
            });

            int blockedCount = 0;

            // find good blocker
            Permanent blocker = getWorstCreature(survivedAndKillBlocker, survivedBlockers);
            if (blocker != null) {
                combatInfo.addPair(attacker, blocker);
                removeWorstCreature(blocker, blockers, survivedAndKillBlocker, survivedBlockers);
                blockedCount++;
            }

            // find good sacrifices (chump blocks also supported due bad game score on loose)
            // TODO: add chump blocking support here?
            // TODO: there are many triggers on damage, attack, etc - it can't be processed without real game simulations
            if (blocker == null) {
                blocker = getWorstCreature(diedBlockers);
                if (blocker != null) {
                    int diffBlockingScore = blockingDiffScore.getOrDefault(blocker, 0);
                    int diffNonBlockingScore = nonBlockingDiffScore.getOrDefault(blocker, 0);
                    if (diffBlockingScore >= 0 || diffBlockingScore > diffNonBlockingScore) {
                        // it's good - can sacrifice and get better game state, also protect from game loose
                        combatInfo.addPair(attacker, blocker);
                        removeWorstCreature(blocker, blockers, diedBlockers);
                        blockedCount++;
                    }
                }
            }

            // find blockers for restrictions
            while (true) {
                if (blockers.isEmpty()) {
                    break;
                }

                // TODO: add multiple use case support with min/max blockedBy conditional and other
                //   see all possible use cases in checkBlockRestrictions, checkBlockRequirementsAfter and checkBlockRestrictionsAfter

                // effects support: can't be blocked except by xxx or more creatures
                if (blockedCount > 0 && attacker.getMinBlockedBy() > blockedCount) {
                    // it already has 1 blocker (killer in best use case), so no needs in second killer
                    blocker = getWorstCreature(survivedBlockers, survivedAndKillBlocker, diedBlockers);
                    if (blocker != null) {
                        combatInfo.addPair(attacker, blocker);
                        removeWorstCreature(blocker, blockers, survivedBlockers, survivedAndKillBlocker, diedBlockers);
                        blockedCount++;
                        continue; // try to find next required blocker
                    } else {
                        // invalid configuration, must stop
                        break;
                    }
                }

                // no more active restrictions
                break;
            }

            // no more blockers to use
            if (blockers.isEmpty()) {
                break;
            }
        }

        // Lethal-prevention & trample multi-blocking pass:
        // If projected combat damage (including trample overflow from already-blocked attackers) would still be lethal,
        // commit additional blockers (starting with the cheapest creatures/tokens) until the defending player survives.
        addLethalPreventionBlockers(game, defenderId, attackers, blockers, combatInfo);

        return combatInfo;
    }

    private static void addLethalPreventionBlockers(
            Game game,
            UUID defenderId,
            List<Permanent> blockableAttackers,
            List<Permanent> remainingBlockers,
            CombatInfo combatInfo
    ) {
        Player defender = game.getPlayer(defenderId);
        if (defender == null || remainingBlockers.isEmpty() || defender.getLife() <= 0 || !defender.isLifeTotalCanChange()) {
            return;
        }
        CombatEvaluator eval = new CombatEvaluator();
        // Sort remaining blockers cheapest first (tokens before non-tokens, lowest combat score first)
        List<Permanent> pool = new ArrayList<>(remainingBlockers);
        pool.sort(Comparator
                .comparingInt((Permanent p) -> p instanceof PermanentToken ? 0 : 1)
                .thenComparingInt(p -> eval.evaluate(p, game)));

        while (!pool.isEmpty()) {
            int incoming = projectedDamageToPlayer(game, defenderId, combatInfo);
            boolean lifeLethal = incoming >= defender.getLife();
            Permanent lethalCommander = findLethalCommanderAttacker(game, defenderId, blockableAttackers, combatInfo);
            if (!lifeLethal && lethalCommander == null) {
                break;
            }
            // Find the assignment (attacker + cheapest legal blocker(s)) that prevents the most damage
            Permanent bestAttacker = null;
            List<Permanent> bestBlockers = null;
            int bestPrevented = 0;

            List<Permanent> candidates = (!lifeLethal && lethalCommander != null)
                    ? Collections.singletonList(lethalCommander)
                    : blockableAttackers;

            for (Permanent attacker : candidates) {
                if (!isAttackingPlayer(game, attacker, defenderId)) {
                    continue;
                }
                int remDmg = projectedDamageFromAttacker(attacker, combatInfo);
                if (remDmg <= 0) {
                    continue;
                }
                List<Permanent> alreadyAssigned = combatInfo.getCombat().getOrDefault(attacker, Collections.emptyList());
                int maxBlockedBy = attacker.getMaxBlockedBy();
                if (maxBlockedBy > 0 && alreadyAssigned.size() >= maxBlockedBy) {
                    continue;
                }
                int minBlockedBy = Math.max(1, attacker.getMinBlockedBy());
                int needed = alreadyAssigned.isEmpty() ? minBlockedBy : 1;
                if (maxBlockedBy > 0 && alreadyAssigned.size() + needed > maxBlockedBy) {
                    continue;
                }

                List<Permanent> eligible = new ArrayList<>();
                for (Permanent candidate : pool) {
                    if (candidate.canBlock(attacker.getId(), game)) {
                        eligible.add(candidate);
                        if (eligible.size() == needed) {
                            break;
                        }
                    }
                }
                if (eligible.size() < needed) {
                    continue;
                }

                int prevented = damagePreventedByAdding(attacker, eligible, remDmg);
                if (prevented > bestPrevented) {
                    bestPrevented = prevented;
                    bestAttacker = attacker;
                    bestBlockers = eligible;
                }
            }

            if (bestAttacker == null || bestBlockers == null || bestPrevented <= 0) {
                break;
            }
            for (Permanent b : bestBlockers) {
                combatInfo.addPair(bestAttacker, b);
                pool.remove(b);
                remainingBlockers.remove(b);
            }
        }
    }

    private static Permanent findLethalCommanderAttacker(
            Game game,
            UUID defenderId,
            List<Permanent> blockableAttackers,
            CombatInfo combatInfo
    ) {
        for (Permanent attacker : blockableAttackers) {
            if (!isAttackingPlayer(game, attacker, defenderId)) {
                continue;
            }
            Player controller = game.getPlayer(attacker.getControllerId());
            if (controller == null) {
                continue;
            }
            Set<UUID> commanders = game.getCommandersIds(controller, CommanderCardType.COMMANDER_OR_OATHBREAKER, false);
            if (!commanders.contains(attacker.getId())) {
                continue;
            }
            CommanderInfoWatcher watcher = game.getState().getWatcher(CommanderInfoWatcher.class, attacker.getId());
            if (watcher == null) {
                continue;
            }
            int prior = watcher.getDamageToPlayer().getOrDefault(defenderId, 0);
            int projected = projectedDamageFromAttacker(attacker, combatInfo);
            if (projected > 0 && prior + projected >= 21) {
                return attacker;
            }
        }
        return null;
    }

    private static boolean isAttackingPlayer(Game game, Permanent attacker, UUID defenderId) {
        CombatGroup group = game.getCombat().findGroup(attacker.getId());
        return group != null && defenderId.equals(group.getDefenderId());
    }

    static int projectedDamageToPlayer(Game game, UUID defenderId, CombatInfo combatInfo) {
        int total = 0;
        for (CombatGroup group : game.getCombat().getGroups()) {
            if (!defenderId.equals(group.getDefenderId())) {
                continue;
            }
            for (UUID attackerId : group.getAttackers()) {
                Permanent attacker = game.getPermanent(attackerId);
                if (attacker != null) {
                    total += projectedDamageFromAttacker(attacker, combatInfo);
                }
            }
        }
        return total;
    }

    static int projectedDamageFromAttacker(Permanent attacker, CombatInfo combatInfo) {
        if (attacker.getAbilities().containsKey(InfectAbility.getInstance().getId())) {
            return 0;
        }
        int power = Math.max(0, attacker.getPower().getValue());
        boolean doubleStrike = attacker.getAbilities().containsKey(DoubleStrikeAbility.getInstance().getId());
        int totalPower = doubleStrike ? power * 2 : power;
        List<Permanent> assigned = combatInfo.getCombat().getOrDefault(attacker, Collections.emptyList());
        if (assigned.isEmpty()) {
            return totalPower;
        }
        if (!attacker.getAbilities().containsKey(TrampleAbility.getInstance().getId())) {
            return 0;
        }
        boolean deathtouch = attacker.getAbilities().containsKey(DeathtouchAbility.getInstance().getId());
        int absorbed = 0;
        for (Permanent b : assigned) {
            absorbed += deathtouch ? 1 : Math.max(0, b.getToughness().getValue());
        }
        return Math.max(0, totalPower - absorbed);
    }

    private static int damagePreventedByAdding(Permanent attacker, List<Permanent> newBlockers, int currentRemaining) {
        if (currentRemaining <= 0) {
            return 0;
        }
        if (!attacker.getAbilities().containsKey(TrampleAbility.getInstance().getId())) {
            return currentRemaining;
        }
        boolean deathtouch = attacker.getAbilities().containsKey(DeathtouchAbility.getInstance().getId());
        int absorbed = 0;
        for (Permanent b : newBlockers) {
            absorbed += deathtouch ? 1 : Math.max(0, b.getToughness().getValue());
        }
        return Math.min(currentRemaining, absorbed);
    }

    /**
     * Game simulations to find all survived/killer blocker
     */
    private static List<SurviveInfo> getBlockersThatWillSurvive2(Game game, UUID attackerId, UUID defenderId, Permanent attacker, List<Permanent> possibleBlockers) {
        List<SurviveInfo> res = new ArrayList<>();
        for (Permanent blocker : possibleBlockers) {
            // TODO: enable willItSurviveSimulation and check stability
            SurviveInfo info = willItSurviveSimple(game, attackerId, defenderId, attacker, blocker);
            if (info == null) {
                continue;
            }
            info.setBlocker(blocker);
            res.add(info);
        }
        return res;
    }

    public static SurviveInfo willItSurviveSimulation(Game originalGame, UUID attackingPlayerId, UUID defendingPlayerId, Permanent attacker, Permanent blocker) {
        Game sim = originalGame.createSimulationForAI();
        if (blocker == null || attacker == null || sim.getPlayer(defendingPlayerId) == null) {
            return null;
        }

        // TODO: need code research, possible bugs in miss prepare code due real combat logic
        // TODO: bugged, miss combat.clear code (possible bugs - wrong blocker declare by AI on multiple options?)
        Combat combat = sim.getCombat();
        combat.setAttacker(attackingPlayerId);
        combat.setDefenders(sim);
        int startScore = GameStateEvaluator2.evaluate(defendingPlayerId, sim).getTotalScore();

        // real game simulation
        // TODO: need debug and testing, old code from 2012
        //   must have infinite/freeze protection (e.g. limit stack resolves)

        // declare
        sim.getPlayer(defendingPlayerId).declareBlocker(defendingPlayerId, blocker.getId(), attacker.getId(), sim);
        sim.fireEvent(GameEvent.getEvent(GameEvent.EventType.DECLARED_BLOCKERS, defendingPlayerId, defendingPlayerId));
        sim.checkStateAndTriggered();
        resolveStackForSim(sim);
        sim.fireEvent(GameEvent.getEvent(GameEvent.EventType.DECLARE_BLOCKERS_STEP_POST, sim.getActivePlayerId(), sim.getActivePlayerId()));

        // combat
        simulateStep(sim, new CombatDamageStep(true));
        simulateStep(sim, new CombatDamageStep(false));
        simulateStep(sim, new EndOfCombatStep());

        // after
        sim.checkStateAndTriggered();
        resolveStackForSim(sim);

        int endBlockingScore = GameStateEvaluator2.evaluate(defendingPlayerId, sim).getTotalScore();
        int endNonBlockingScore = startScore; // TODO: implement
        return new SurviveInfo(
                !sim.getBattlefield().containsPermanent(attacker.getId()),
                !sim.getBattlefield().containsPermanent(blocker.getId()),
                endBlockingScore - startScore,
                endNonBlockingScore - startScore
        );
    }

    public static SurviveInfo willItSurviveSimple(Game originalGame, UUID attackingPlayerId, UUID defendingPlayerId, Permanent attacker, Permanent blocker) {
        Game sim = originalGame.createSimulationForAI();
        if (blocker == null || attacker == null || sim.getPlayer(defendingPlayerId) == null) {
            return null;
        }

        Combat combat = sim.getCombat();
        combat.setAttacker(attackingPlayerId);
        combat.setDefenders(sim);

        Game simNonBlocking = sim.copy();

        // attacker tapped before attack, it will add additional score to blocker, but it must be ignored
        // so blocker will block same creature with same score without penalty
        int startScore = GameStateEvaluator2.evaluate(defendingPlayerId, sim, false).getTotalScore();

        // fake combat simulation (simple damage simulation)
        Permanent simAttacker = sim.getPermanent(attacker.getId());
        Permanent simBlocker = sim.getPermanent(blocker.getId());
        if (simAttacker == null || simBlocker == null) {
            throw new IllegalArgumentException("Broken sim game, can't find attacker or blocker");
        }
        // don't ask about that hacks - just replace to real combat simulation someday (another hack but with full stack resolve)
        boolean attackerTrample = simAttacker.getAbilities().containsKey(TrampleAbility.getInstance().getId());
        boolean attackerDeathtouch = simAttacker.getAbilities().containsKey(DeathtouchAbility.getInstance().getId());
        // first damage step
        int firstOverflow = simulateCombatDamageWithTrample(sim, simAttacker, simBlocker, true, attackerTrample, attackerDeathtouch);
        simulateCombatDamage(sim, simBlocker, simAttacker, true);
        simAttacker.applyDamage(sim);
        simBlocker.applyDamage(sim);
        if (firstOverflow > 0 && sim.getPlayer(defendingPlayerId) != null) {
            sim.getPlayer(defendingPlayerId).damage(firstOverflow, simAttacker.getId(), null, sim, true, true);
        }
        sim.checkStateAndTriggered();
        sim.processAction();
        // second damage step
        boolean attackerAlive = sim.getPermanent(simAttacker.getId()) != null;
        boolean blockerAlive = sim.getPermanent(simBlocker.getId()) != null;
        if (attackerAlive && blockerAlive) {
            int secondOverflow = simulateCombatDamageWithTrample(sim, simAttacker, simBlocker, false, attackerTrample, attackerDeathtouch);
            simulateCombatDamage(sim, simBlocker, simAttacker, false);
            simAttacker.applyDamage(sim);
            simBlocker.applyDamage(sim);
            if (secondOverflow > 0 && sim.getPlayer(defendingPlayerId) != null) {
                sim.getPlayer(defendingPlayerId).damage(secondOverflow, simAttacker.getId(), null, sim, true, true);
            }
            sim.checkStateAndTriggered();
            sim.processAction();
        } else if (attackerAlive && !blockerAlive && attackerTrample
                && CombatGroup.dealsDamageThisStep(simAttacker, false, sim)
                && sim.getPlayer(defendingPlayerId) != null) {
            int secondHit = Math.max(0, simAttacker.getPower().getValue());
            if (secondHit > 0) {
                sim.getPlayer(defendingPlayerId).damage(secondHit, simAttacker.getId(), null, sim, true, true);
                sim.checkStateAndTriggered();
                sim.processAction();
            }
        }

        // fake non-block simulation (account for double strike)
        int unblockedDamage = Math.max(0, attacker.getPower().getValue());
        if (attacker.getAbilities().containsKey(DoubleStrikeAbility.getInstance().getId())) {
            unblockedDamage *= 2;
        }
        simNonBlocking.getPlayer(defendingPlayerId).damage(
                unblockedDamage,
                attacker.getId(),
                null,
                simNonBlocking,
                true,
                true
        );
        simNonBlocking.checkStateAndTriggered();
        simNonBlocking.processAction();

        int endBlockingScore = GameStateEvaluator2.evaluate(defendingPlayerId, sim, false).getTotalScore();
        int endNonBlockingScore = GameStateEvaluator2.evaluate(defendingPlayerId, simNonBlocking, false).getTotalScore();
        return new SurviveInfo(
                !sim.getBattlefield().containsPermanent(attacker.getId()),
                !sim.getBattlefield().containsPermanent(blocker.getId()),
                endBlockingScore - startScore,
                endNonBlockingScore - startScore
        );
    }

    private static void simulateCombatDamage(Game sim, Permanent fromCreature, Permanent toCreature, boolean isFirstDamageStep) {
        Ability fakeAbility = new SimpleStaticAbility(null);
        if (CombatGroup.dealsDamageThisStep(fromCreature, isFirstDamageStep, sim)) {
            fakeAbility.setSourceId(fromCreature.getId());
            fakeAbility.setControllerId(fromCreature.getControllerId());
            toCreature.damage(fromCreature.getPower().getValue(), fromCreature.getId(), fakeAbility, sim, true, true);
        }
    }

    private static int simulateCombatDamageWithTrample(
            Game sim,
            Permanent attacker,
            Permanent blocker,
            boolean isFirstDamageStep,
            boolean trample,
            boolean deathtouch
    ) {
        if (!CombatGroup.dealsDamageThisStep(attacker, isFirstDamageStep, sim)) {
            return 0;
        }
        int power = Math.max(0, attacker.getPower().getValue());
        int assignedToBlocker = power;
        int overflow = 0;
        if (trample) {
            int remainingToughness = Math.max(0, blocker.getToughness().getValue() - blocker.getDamage());
            int lethalNeeded = deathtouch ? Math.min(1, remainingToughness) : remainingToughness;
            assignedToBlocker = Math.min(power, lethalNeeded);
            overflow = Math.max(0, power - assignedToBlocker);
        }
        if (assignedToBlocker > 0) {
            Ability fakeAbility = new SimpleStaticAbility(null);
            fakeAbility.setSourceId(attacker.getId());
            fakeAbility.setControllerId(attacker.getControllerId());
            blocker.damage(assignedToBlocker, attacker.getId(), fakeAbility, sim, true, true);
        }
        return overflow;
    }

    private static final int MAX_SIM_STACK_RESOLUTIONS = 100;

    private static void resolveStackForSim(Game sim) {
        int resolved = 0;
        while (!sim.getStack().isEmpty()) {
            if (Thread.currentThread().isInterrupted()) {
                throw new SimulationInterruptedException();
            }
            if (++resolved > MAX_SIM_STACK_RESOLUTIONS) {
                break;
            }
            sim.getStack().resolve(sim);
            sim.applyEffects();
        }
    }

    private static void simulateStep(Game sim, Step step) {
        sim.getPhase().setStep(step);
        if (!step.skipStep(sim, sim.getActivePlayerId())) {
            step.beginStep(sim, sim.getActivePlayerId());
            // The following commented out call produces random freezes.
            //game.checkStateAndTriggered();
            resolveStackForSim(sim);
            step.endStep(sim, sim.getActivePlayerId());
        }
    }
}
