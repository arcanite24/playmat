package org.mage.test.cards.rules;

import mage.abilities.keyword.HasteAbility;
import mage.constants.PhaseStep;
import mage.constants.Zone;
import mage.counters.CounterType;
import org.junit.Test;
import org.mage.test.serverside.base.CardTestPlayerBase;

/**
 * Regression tests for patron-reported rules bugs:
 * - Anger in graveyard after an opponent reanimates it and it dies.
 * - Summon: Fenrir chapter II delayed +1/+1 counter replacement effect when the next creature spell is countered.
 */
public class GraveyardAndDelayedCounterBugsTest extends CardTestPlayerBase {

    @Test
    public void testAngerGrantsHasteAfterOpponentReanimatesAndItDies() {
        addCard(Zone.GRAVEYARD, playerA, "Anger");
        addCard(Zone.BATTLEFIELD, playerA, "Blood Crypt");
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 2);
        addCard(Zone.HAND, playerA, "Grizzly Bears");

        addCard(Zone.BATTLEFIELD, playerB, "Swamp", 1);
        addCard(Zone.BATTLEFIELD, playerB, "Mountain", 1);
        addCard(Zone.HAND, playerB, "Reanimate");
        addCard(Zone.HAND, playerB, "Lightning Bolt");

        // Turn 2: Opponent reanimates playerA's Anger, then kills it so it returns to playerA's graveyard.
        castSpell(2, PhaseStep.PRECOMBAT_MAIN, playerB, "Reanimate", "Anger");
        waitStackResolved(2, PhaseStep.PRECOMBAT_MAIN);
        castSpell(2, PhaseStep.PRECOMBAT_MAIN, playerB, "Lightning Bolt", "Anger");

        // Turn 3: Player A casts Grizzly Bears; Anger is back in playerA's graveyard and playerA controls Blood Crypt (a Mountain).
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");

        setStopAt(3, PhaseStep.BEGIN_COMBAT);
        execute();

        assertGraveyardCount(playerA, "Anger", 1);
        assertPermanentCount(playerA, "Grizzly Bears", 1);
        assertAbility(playerA, "Grizzly Bears", HasteAbility.getInstance(), true);
    }

    @Test
    public void testSummonFenrirNormalCastGetsCounter() {
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 5);
        addCard(Zone.HAND, playerA, "Summon: Fenrir");
        addCard(Zone.HAND, playerA, "Grizzly Bears");
        addCard(Zone.LIBRARY, playerA, "Forest", 5);

        // Turn 1: Cast Summon: Fenrir (Chapter I triggers).
        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Summon: Fenrir");

        // Turn 3: Chapter II resolves on precombat main; next creature spell this turn enters with a +1/+1 counter.
        waitStackResolved(3, PhaseStep.PRECOMBAT_MAIN);
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");

        setStopAt(3, PhaseStep.BEGIN_COMBAT);
        execute();

        assertPermanentCount(playerA, "Grizzly Bears", 1);
        assertCounterCount(playerA, "Grizzly Bears", CounterType.P1P1, 1);
    }

    @Test
    public void testSummonFenrirCounteredToHandDoesNotPersistToNextTurnOrSameTurnRecast() {
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 6);
        addCard(Zone.HAND, playerA, "Summon: Fenrir");
        addCard(Zone.HAND, playerA, "Grizzly Bears");
        addCard(Zone.LIBRARY, playerA, "Forest", 10);

        addCard(Zone.BATTLEFIELD, playerB, "Island", 2);
        addCard(Zone.HAND, playerB, "Remand");

        // Turn 1: Cast Summon: Fenrir (Chapter I).
        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Summon: Fenrir");

        // Turn 3: Chapter II resolves. Cast Grizzly Bears, Remand counters it back to hand while
        // Fenrir's delayed trigger adds the +1/+1 replacement effect for that cast.
        waitStackResolved(3, PhaseStep.PRECOMBAT_MAIN, playerA);
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerB, "Remand", "Grizzly Bears", "Grizzly Bears", StackClause.WHILE_ON_STACK);

        // Turn 5: Fenrir hits Chapter III and is sacrificed. Player A recasts Grizzly Bears from hand.
        waitStackResolved(5, PhaseStep.PRECOMBAT_MAIN);
        castSpell(5, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");

        setStopAt(5, PhaseStep.BEGIN_COMBAT);
        execute();

        assertGraveyardCount(playerA, "Summon: Fenrir", 1);
        assertPermanentCount(playerA, "Grizzly Bears", 1);
        assertCounterCount(playerA, "Grizzly Bears", CounterType.P1P1, 0);
    }

    @Test
    public void testSummonFenrirCounteredToHandDoesNotApplyOnSameTurnRecast() {
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 6);
        addCard(Zone.HAND, playerA, "Summon: Fenrir");
        addCard(Zone.HAND, playerA, "Grizzly Bears");
        addCard(Zone.LIBRARY, playerA, "Forest", 10);

        addCard(Zone.BATTLEFIELD, playerB, "Island", 2);
        addCard(Zone.HAND, playerB, "Remand");

        // Turn 1: Cast Summon: Fenrir (Chapter I).
        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Summon: Fenrir");

        // Turn 3: Chapter II resolves. Cast Grizzly Bears, Remand returns it to hand, then recast same turn.
        waitStackResolved(3, PhaseStep.PRECOMBAT_MAIN, playerA);
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerB, "Remand", "Grizzly Bears", "Grizzly Bears", StackClause.WHILE_ON_STACK);
        waitStackResolved(3, PhaseStep.PRECOMBAT_MAIN, playerA);
        castSpell(3, PhaseStep.PRECOMBAT_MAIN, playerA, "Grizzly Bears");

        setStopAt(3, PhaseStep.BEGIN_COMBAT);
        execute();

        assertPermanentCount(playerA, "Grizzly Bears", 1);
        assertCounterCount(playerA, "Grizzly Bears", CounterType.P1P1, 0);
    }
}
