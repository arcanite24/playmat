package org.mage.test.cards.abilities.other;

import mage.MageObject;
import mage.abilities.Ability;
import mage.constants.PhaseStep;
import mage.constants.Zone;
import mage.game.Game;
import mage.player.human.HumanPlayer;
import mage.players.Player;
import mage.target.Target;
import org.junit.Assert;
import org.junit.Test;
import org.mage.test.serverside.base.CardTestPlayerBase;

import java.util.LinkedHashMap;
import java.util.Map;
import java.util.UUID;

public class BugBashPlayerAndAiTest extends CardTestPlayerBase {

    @Test
    public void testReplacementEffectAutoPicksIdenticalCopiesIgnoringObjectIds() {
        addCard(Zone.BATTLEFIELD, playerA, "Echoes of Eternity", 2);
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        HumanPlayer hp = new HumanPlayer("Tester", mage.constants.RangeOfInfluence.ALL, 10);
        hp.setUserData(mage.players.net.UserData.getDefaultUserDataView());

        Map<String, String> identical = new LinkedHashMap<>();
        identical.put("k1", "Echoes of Eternity [a1b]: copy that spell");
        identical.put("k2", "Echoes of Eternity [c2d]: copy that spell");
        Map<String, MageObject> objs = new LinkedHashMap<>();
        int picked = hp.chooseReplacementEffect(identical, objs, currentGame);
        Assert.assertEquals("identical replacement effects with different [hex] ids must auto-pick index 0", 0, picked);
    }

    @Test
    public void testMoggAssassinSetsOpponentAsControllerOfSecondTarget() {
        addCard(Zone.BATTLEFIELD, playerA, "Mogg Assassin");
        addCard(Zone.BATTLEFIELD, playerB, "Grizzly Bears");
        addCard(Zone.BATTLEFIELD, playerA, "Llanowar Elves");
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        Ability ability = getPermanent("Mogg Assassin", playerA).getAbilities().stream()
                .filter(a -> a.getTargets().size() == 2)
                .findFirst()
                .orElseThrow(AssertionError::new);
        ability.setControllerId(playerA.getId());
        ability.adjustTargets(currentGame);

        Target second = ability.getTargets().get(1);
        Assert.assertEquals("opponent must control the second target of Mogg Assassin",
                playerB.getId(), second.getTargetController());

        // Simulate AI filling both targets; clearing non-self targetController picks must leave target 1 unchosen
        UUID elfId = getPermanent("Llanowar Elves", playerA).getId();
        UUID bearId = getPermanent("Grizzly Bears", playerB).getId();
        ability.getTargets().get(0).add(bearId, currentGame);
        second.add(elfId, currentGame);
        for (Target t : ability.getTargets()) {
            if (t.getTargetController() != null && !t.getTargetController().equals(playerA.getId())) {
                t.clearChosen();
            }
        }
        Assert.assertTrue("target 0 chosen by AI remains chosen", ability.getTargets().get(0).isChosen(currentGame));
        Assert.assertFalse("target 1 controlled by opponent must be cleared before activateAbility", second.isChosen(currentGame));
    }
}
