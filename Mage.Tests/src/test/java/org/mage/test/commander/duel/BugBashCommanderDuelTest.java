package org.mage.test.commander.duel;

import mage.constants.PhaseStep;
import mage.constants.Zone;
import org.junit.Test;
import org.mage.test.serverside.base.CardTestCommanderDuelBase;

public class BugBashCommanderDuelTest extends CardTestCommanderDuelBase {

    @Test
    public void testGhaltaCombatDamageDoesNotPrematurelyKillAtFortyLife() {
        addCard(Zone.COMMAND, playerA, "Ghalta, Primal Hunger");
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 12);

        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Ghalta, Primal Hunger");
        attack(3, playerA, "Ghalta, Primal Hunger");

        setStopAt(3, PhaseStep.END_COMBAT);
        execute();

        assertLife(playerB, 28);
        org.junit.Assert.assertFalse("playerA must not have won after 12 commander damage", playerA.hasWon());
        org.junit.Assert.assertFalse("playerB must not have lost after 12 commander damage", playerB.hasLost());
    }

    @Test
    public void testCommanderTwentyOneCombatDamageLoses() {
        addCard(Zone.COMMAND, playerA, "Ghalta, Primal Hunger");
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 12);

        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Ghalta, Primal Hunger");
        attack(3, playerA, "Ghalta, Primal Hunger");
        attack(5, playerA, "Ghalta, Primal Hunger");

        setStopAt(5, PhaseStep.POSTCOMBAT_MAIN);
        execute();

        assertLostTheGame(playerB);
    }
}
