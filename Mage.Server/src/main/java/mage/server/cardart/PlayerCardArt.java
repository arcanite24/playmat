package mage.server.cardart;

import java.util.List;

/**
 * A player's own card art, which everyone at the table sees on that player's cards.
 */
public class PlayerCardArt {
    /** the player, as the caller wrote the name */
    public String name;
    public List<CardArt> art;
}
