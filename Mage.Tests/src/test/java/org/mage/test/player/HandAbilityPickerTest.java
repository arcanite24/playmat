package org.mage.test.player;

import mage.abilities.ActivatedAbility;
import mage.abilities.keyword.CyclingAbility;
import mage.cards.Card;
import mage.cards.CardSetInfo;
import mage.cards.basiclands.Forest;
import mage.cards.decks.Deck;
import mage.cards.g.GenerousEnt;
import mage.constants.MultiplayerAttackOption;
import mage.constants.RangeOfInfluence;
import mage.constants.Rarity;
import mage.constants.Zone;
import mage.game.Game;
import mage.game.TwoPlayerDuel;
import mage.game.mulligan.LondonMulligan;
import mage.player.human.HumanPlayer;
import org.junit.Assert;
import org.junit.Test;

import java.util.Collections;

/**
 * Clicking a card in hand when only a non-primary ability (e.g. Forestcycling on Generous Ent) is legal
 * must show the ability picker rather than auto-activating the ability (#610).
 */
public class HandAbilityPickerTest {

    private static final class ProbeHumanPlayer extends HumanPlayer {
        ProbeHumanPlayer(String name) {
            super(name, RangeOfInfluence.ALL, 5);
        }

        boolean suppresses(ActivatedAbility ability, Game game) {
            return suppressAbilityPicker(ability, game);
        }
    }

    private TwoPlayerDuel setupGame(ProbeHumanPlayer player) {
        TwoPlayerDuel game = new TwoPlayerDuel(
                MultiplayerAttackOption.LEFT, RangeOfInfluence.ALL, new LondonMulligan(0), 60, 20, 7);
        game.addPlayer(player, new Deck());
        game.addPlayer(new ProbeHumanPlayer("Opponent"), new Deck());
        return game;
    }

    private Card putInHand(Game game, ProbeHumanPlayer player, Card card) {
        game.loadCards(Collections.singleton(card), player.getId());
        game.getState().setZone(card.getId(), Zone.HAND);
        player.getHand().add(card);
        return card;
    }

    @Test
    public void generousEntCyclingInHandIsNotSuppressed() {
        ProbeHumanPlayer player = new ProbeHumanPlayer("Me");
        TwoPlayerDuel game = setupGame(player);
        Card ent = putInHand(game, player, new GenerousEnt(
                player.getId(), new CardSetInfo("Generous Ent", "LTR", "169", Rarity.COMMON)));

        ActivatedAbility cycling = ent.getAbilities(game).stream()
                .filter(CyclingAbility.class::isInstance)
                .map(ActivatedAbility.class::cast)
                .findFirst()
                .orElseThrow(() -> new AssertionError("Generous Ent should have Forestcycling"));

        Assert.assertFalse(
                "Forestcycling in hand must show the ability picker so the player can cancel",
                player.suppresses(cycling, game));
        Assert.assertTrue(
                "Primary creature cast in hand stays one-click when it is the only option",
                player.suppresses(ent.getSpellAbility(), game));
    }

    @Test
    public void normalLandPlayInHandStaysSuppressed() {
        ProbeHumanPlayer player = new ProbeHumanPlayer("Me");
        TwoPlayerDuel game = setupGame(player);
        Card forest = putInHand(game, player, new Forest(
                player.getId(), new CardSetInfo("Forest", "LTR", "270", Rarity.LAND)));

        ActivatedAbility playLand = forest.getAbilities(game).stream()
                .filter(ActivatedAbility.class::isInstance)
                .map(ActivatedAbility.class::cast)
                .findFirst()
                .orElseThrow(() -> new AssertionError("Forest should have PlayLandAbility"));

        Assert.assertTrue(
                "Playing a basic land from hand stays one-click",
                player.suppresses(playLand, game));
    }
}
