package org.mage.test.cards.abilities.other;

import mage.abilities.Ability;
import mage.abilities.common.SimpleActivatedAbility;
import mage.abilities.effects.common.GainLifeEffect;
import mage.abilities.keyword.EquipAbility;
import mage.cards.Card;
import mage.cards.CardsImpl;
import mage.constants.CardType;
import mage.constants.PhaseStep;
import mage.constants.SubType;
import mage.constants.Zone;
import mage.game.LookedAt;
import mage.game.permanent.Permanent;
import mage.players.net.UserData;
import mage.target.Target;
import mage.target.common.TargetControlledCreaturePermanent;
import mage.target.targetpointer.FixedTarget;
import mage.view.CardView;
import mage.view.CardsView;
import mage.view.LookedAtView;
import mage.view.SimpleCardView;
import org.junit.Assert;
import org.junit.Test;
import org.mage.test.serverside.base.CardTestPlayerBase;

import java.util.Collections;
import java.util.UUID;

public class BugBash20261222Test extends CardTestPlayerBase {

    @Test
    public void testCardsViewNeverDropsAbilityWithoutSourceObject() {
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        Ability orphan = new SimpleActivatedAbility(Zone.BATTLEFIELD, new GainLifeEffect(1), null);
        orphan.setSourceId(UUID.randomUUID());

        CardsView view = new CardsView(Collections.singletonList(orphan), currentGame);
        Assert.assertEquals("orphan ability must still be present in CardsView", 1, view.size());
        Assert.assertTrue(view.containsKey(orphan.getId()));
    }

    @Test
    public void testAdventureCastFromExileNullExileZoneDoesNotThrow() {
        addCard(Zone.HAND, playerA, "Grizzly Bears");
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        Card card = playerA.getHand().getCards(currentGame).iterator().next();
        try {
            Class<?> cls = Class.forName("mage.abilities.effects.common.AdventureCastFromExileEffect");
            java.lang.reflect.Constructor<?> ctor = cls.getDeclaredConstructor();
            ctor.setAccessible(true);
            mage.abilities.effects.AsThoughEffect effect = (mage.abilities.effects.AsThoughEffect) ctor.newInstance();
            effect.setTargetPointer(new FixedTarget(card, currentGame));

            Ability source = new SimpleActivatedAbility(Zone.BATTLEFIELD, new GainLifeEffect(1), null);
            source.setControllerId(playerA.getId());

            Assert.assertFalse("must return false without NPE when adventure exile zone is null",
                    effect.applies(card.getId(), source, playerA.getId(), currentGame));
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        }
    }

    @Test
    public void testEquipDoesNotAutoChooseAtLevelOneButDoesAtLevelTwo() {
        addCard(Zone.BATTLEFIELD, playerA, "Grizzly Bears");
        addCard(Zone.BATTLEFIELD, playerA, "Short Sword");
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        Permanent bear = getPermanent("Grizzly Bears", playerA);
        EquipAbility equip = new EquipAbility(1);
        equip.setControllerId(playerA.getId());
        Target target = equip.getTargets().get(0);
        Assert.assertTrue(target instanceof TargetControlledCreaturePermanent);

        mage.player.human.HumanPlayer human = new mage.player.human.HumanPlayer("HumanA", mage.constants.RangeOfInfluence.ALL, 10);
        UserData ud = UserData.getDefaultUserDataView();
        human.setUserData(ud);
        UUID origId = playerA.getId();
        java.util.Map<UUID, mage.players.Player> players = currentGame.getState().getPlayers();
        mage.players.Player origPlayer = players.get(origId);
        try {
            // Set HumanPlayer's id via reflection to match playerA so battlefield controller checks match
            java.lang.reflect.Field idField = mage.players.PlayerImpl.class.getDeclaredField("playerId");
            idField.setAccessible(true);
            idField.set(human, origId);
            players.put(origId, human);

            ud.setAutoTargetLevel(1);
            Assert.assertNull("Equip must not auto-choose lone creature at autoTargetLevel=1",
                    target.tryToAutoChoose(origId, equip, currentGame, Collections.singletonList(bear.getId())));

            ud.setAutoTargetLevel(2);
            Assert.assertEquals("Equip should still auto-choose at autoTargetLevel=2",
                    bear.getId(), target.tryToAutoChoose(origId, equip, currentGame, Collections.singletonList(bear.getId())));
        } catch (ReflectiveOperationException e) {
            throw new AssertionError(e);
        } finally {
            players.put(origId, origPlayer);
        }
    }

    @Test
    public void testLookedAtViewPreservesOwnerAndHandZone() {
        addCard(Zone.HAND, playerB, "Lightning Bolt");
        setStopAt(1, PhaseStep.PRECOMBAT_MAIN);
        execute();

        Card bolt = playerB.getHand().getCards(currentGame).iterator().next();
        CardsImpl cards = new CardsImpl(bolt);
        mage.player.human.HumanPlayer viewer = new mage.player.human.HumanPlayer("Viewer", mage.constants.RangeOfInfluence.ALL, 10);
        final java.util.concurrent.atomic.AtomicReference<LookedAtView> capturedView = new java.util.concurrent.atomic.AtomicReference<>();
        final java.util.concurrent.atomic.AtomicReference<mage.constants.Zone> capturedZone = new java.util.concurrent.atomic.AtomicReference<>();
        currentGame.addTableEventListener(event -> {
            if (event.getEventType() == mage.game.events.TableEvent.EventType.UPDATE) {
                LookedAt la = currentGame.getState().getLookedAt(viewer.getId());
                if (!la.isEmpty()) {
                    capturedZone.set(la.getLookedAtFrom(bolt.getId()));
                    String key = la.keySet().iterator().next();
                    capturedView.set(new LookedAtView(key, la.get(key), currentGame, la));
                }
            }
        });
        viewer.lookAtCards("Gitaxian Probe", cards, currentGame);

        Assert.assertEquals(Zone.HAND, capturedZone.get());
        LookedAtView view = capturedView.get();
        Assert.assertNotNull("LookedAtView must be captured during UPDATE before clearLookedAt", view);
        SimpleCardView entry = view.getCards().get(bolt.getId());
        Assert.assertTrue("LookedAtView entry should be a full CardView", entry instanceof CardView);
        CardView cardView = (CardView) entry;
        Assert.assertEquals(playerB.getId(), cardView.getOwnerId());
        Assert.assertEquals(Zone.HAND, cardView.getZone());
        Assert.assertEquals("Lightning Bolt", cardView.getName());
    }

    @Test
    public void testPowerbalanceRevealsAndCastsMatchingManaValue() {
        addCard(Zone.BATTLEFIELD, playerA, "Powerbalance");
        addCard(Zone.LIBRARY, playerA, "Grizzly Bears"); // MV 2
        skipInitShuffling();

        addCard(Zone.HAND, playerB, "Runeclaw Bear"); // MV 2
        addCard(Zone.BATTLEFIELD, playerB, "Forest", 2);

        castSpell(2, PhaseStep.PRECOMBAT_MAIN, playerB, "Runeclaw Bear");
        setChoice(playerA, true); // reveal top card
        setChoice(playerA, true); // cast for free

        setStopAt(2, PhaseStep.BEGIN_COMBAT);
        execute();

        assertPermanentCount(playerA, "Grizzly Bears", 1);
        assertPermanentCount(playerB, "Runeclaw Bear", 1);
    }

    @Test
    public void testAniktheaCreatesZombieEnchantmentCopyFromGraveyard() {
        addCard(Zone.HAND, playerA, "Anikthea, Hand of Erebos");
        addCard(Zone.BATTLEFIELD, playerA, "Plains", 2);
        addCard(Zone.BATTLEFIELD, playerA, "Swamp", 2);
        addCard(Zone.BATTLEFIELD, playerA, "Forest", 2);
        addCard(Zone.GRAVEYARD, playerA, "Glorious Anthem");

        castSpell(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Anikthea, Hand of Erebos");
        addTarget(playerA, "Glorious Anthem");

        setStopAt(1, PhaseStep.BEGIN_COMBAT);
        execute();

        assertExileCount(playerA, "Glorious Anthem", 1);
        assertPermanentCount(playerA, "Glorious Anthem", 1);
        Permanent token = getPermanent("Glorious Anthem", playerA);
        Assert.assertTrue(token.isCreature(currentGame));
        Assert.assertTrue(token.isEnchantment(currentGame));
        Assert.assertTrue(token.hasSubtype(SubType.ZOMBIE, currentGame));
        Assert.assertTrue(token.getColor(currentGame).isBlack());
        Assert.assertEquals(4, token.getPower().getValue()); // 3/3 boosted +1/+1 by its own Glorious Anthem
        Assert.assertEquals(4, token.getToughness().getValue());
        Assert.assertTrue(token.getCardType(currentGame).contains(CardType.CREATURE));
    }

    @Test
    public void testStackedExtraLandDropsWithPlayFromTopOfLibrary() {
        addCard(Zone.BATTLEFIELD, playerA, "Exploration"); // +1 land
        addCard(Zone.BATTLEFIELD, playerA, "Azusa, Lost but Seeking"); // +2 lands
        addCard(Zone.BATTLEFIELD, playerA, "Oracle of Mul Daya"); // +1 land & play from top
        addCard(Zone.HAND, playerA, "Forest", 2);
        addCard(Zone.LIBRARY, playerA, "Plains", 4);
        skipInitShuffling();

        playLand(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Forest");
        playLand(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Forest");
        playLand(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Plains");
        playLand(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Plains");
        playLand(1, PhaseStep.PRECOMBAT_MAIN, playerA, "Plains");

        setStopAt(1, PhaseStep.BEGIN_COMBAT);
        execute();

        assertPermanentCount(playerA, "Forest", 2);
        assertPermanentCount(playerA, "Plains", 3);
    }
}
