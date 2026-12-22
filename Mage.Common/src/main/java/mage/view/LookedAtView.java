

package mage.view;

import mage.MageObject;
import mage.cards.Card;
import mage.cards.Cards;
import mage.game.Game;
import mage.game.LookedAt;
import mage.game.permanent.Permanent;
import mage.game.permanent.PermanentCard;

import java.io.Serializable;

/**
 *
 * @author BetaSteward_at_googlemail.com, nantuko
 */
public class LookedAtView implements Serializable {

    private final String name;
    private final SimpleCardsView cards = new SimpleCardsView();

    public LookedAtView(String name, Cards cards, Game game) {
        this(name, cards, game, null);
    }

    public LookedAtView(String name, Cards cards, Game game, LookedAt lookedAt) {
        this.name = name;
        for (Card card : cards.getCards(game)) {
            if (card instanceof PermanentCard && card.isFaceDown(game)) {
                MageObject trueCard = ((Permanent) card).getBasicMageObject();
                this.cards.put(card.getId(), new SimpleCardView(trueCard.getId(), trueCard.getExpansionSetCode(), trueCard.getCardNumber(), trueCard.getUsesVariousArt()));
            } else {
                CardView view = new CardView(card, game, false, false);
                if (lookedAt != null) {
                    view.zone = lookedAt.getLookedAtFrom(card.getId());
                }
                this.cards.put(card.getId(), view);
            }
        }
    }

    public String getName() {
        return name;
    }

    public SimpleCardsView getCards() {
        return cards;
    }
}
