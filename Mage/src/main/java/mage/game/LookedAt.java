

package mage.game;

import mage.cards.Card;
import mage.cards.Cards;
import mage.cards.CardsImpl;
import mage.constants.Zone;
import mage.util.Copyable;

import java.io.Serializable;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;

/**
 * @author nantuko
 */
public class LookedAt extends HashMap<String, Cards> implements Serializable, Copyable<LookedAt> {

    // the zone each card was in when it was looked at (matching Revealed.revealedFrom)
    private final Map<UUID, Zone> lookedAtFrom = new HashMap<>();

    public LookedAt() {
    }

    protected LookedAt(final LookedAt lookedAt) {
        for (Map.Entry<String, Cards> entry : lookedAt.entrySet()) {
            this.put(entry.getKey(), entry.getValue().copy());
        }
        this.lookedAtFrom.putAll(lookedAt.lookedAtFrom);
    }

    public void noteZone(Card card, Game game) {
        if (card == null) {
            return;
        }
        Zone zone = game.getState().getZone(card.getId());
        if (zone != null) {
            lookedAtFrom.put(card.getId(), zone);
        }
    }

    public void noteZones(Cards cards, Game game) {
        if (cards == null) {
            return;
        }
        for (UUID cardId : cards) {
            Zone zone = game.getState().getZone(cardId);
            if (zone != null) {
                lookedAtFrom.put(cardId, zone);
            }
        }
    }

    public Zone getLookedAtFrom(UUID cardId) {
        return lookedAtFrom.get(cardId);
    }

    public void add(String name, Card card) {
        this.createLookedAt(name).add(card);
    }

    public void add(String name, Cards cards) {
        if (!this.containsKey(name)) {
            createLookedAt(name);
        }
        this.put(name, cards.copy());
    }

    public Cards createLookedAt(String name) {
        putIfAbsent(name, new CardsImpl());
        return this.get(name);
    }

    public void reset() {
        this.clear();
    }

    @Override
    public void clear() {
        super.clear();
        lookedAtFrom.clear();
    }

    public Card getCard(UUID cardId, Game game) {
        for (Cards cards : this.values()) {
            if (cards.contains(cardId))
                return game.getCard(cardId);
        }
        return null;
    }

    @Override
    public LookedAt copy() {
        return new LookedAt(this);
    }
}
