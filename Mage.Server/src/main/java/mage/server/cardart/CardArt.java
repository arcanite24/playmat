package mage.server.cardart;

/**
 * One picture a player uploaded for a card. Its file is at {@code /card-art/<picture>}.
 */
public class CardArt {
    /** the card's English name: every printing of it shows the picture */
    public String card;
    /** the picture's id, the SHA-256 of its bytes */
    public String picture;
    /** a finished card with its own frame and text; false for just the artwork */
    public boolean fullCard;
    /** bytes */
    public int size;
    public long updatedAt;
    /** whose it is, for staff only */
    public String account;
}
