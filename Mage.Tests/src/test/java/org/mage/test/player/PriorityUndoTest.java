package org.mage.test.player;

import mage.cards.decks.Deck;
import mage.constants.MultiplayerAttackOption;
import mage.constants.RangeOfInfluence;
import mage.game.Game;
import mage.game.TwoPlayerDuel;
import mage.game.mulligan.LondonMulligan;
import mage.game.turn.PreCombatMainPhase;
import mage.game.turn.PreCombatMainStep;
import mage.player.human.HumanPlayer;
import mage.players.net.UserData;
import org.junit.Assert;
import org.junit.Test;

import java.util.concurrent.atomic.AtomicBoolean;

/**
 * HumanPlayer reports isWaitingForPriority() only while blocked inside priority(game),
 * enabling safe Undo tap even when spells are on the stack while refusing it mid-cast/mid-payment.
 */
public class PriorityUndoTest {

    @Test
    public void waitingForPriorityFlagIsScopedToPriorityWait() {
        AtomicBoolean sawWaitingInPriority = new AtomicBoolean(false);
        HumanPlayer me = new HumanPlayer("Me", RangeOfInfluence.ALL, 5) {
            @Override
            protected void prepareForResponse(Game game) {
            }

            @Override
            protected void waitForResponse(Game game) {
                sawWaitingInPriority.set(isWaitingForPriority());
                skip();
            }
        };
        me.setUserData(UserData.getDefaultUserDataView());
        HumanPlayer opponent = new HumanPlayer("Opponent", RangeOfInfluence.ALL, 5);
        TwoPlayerDuel game = new TwoPlayerDuel(
                MultiplayerAttackOption.LEFT, RangeOfInfluence.ALL, new LondonMulligan(0), 60, 20, 7);
        game.addPlayer(me, new Deck());
        game.addPlayer(opponent, new Deck());
        game.getState().getPlayerList().setCurrent(me.getId());
        game.getState().setActivePlayerId(me.getId());
        PreCombatMainPhase phase = new PreCombatMainPhase();
        phase.setStep(new PreCombatMainStep());
        game.getState().getTurn().setPhase(phase);

        Assert.assertFalse("Not waiting before priority()", me.isWaitingForPriority());
        me.priority(game);
        Assert.assertTrue("Waiting flag must be true while blocked in priority()", sawWaitingInPriority.get());
        Assert.assertFalse("Waiting flag must clear after priority() exits", me.isWaitingForPriority());
    }
}
