package mage.server.cardart;

import org.apache.log4j.Logger;

import java.io.File;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.ArrayList;
import java.util.List;
import java.util.regex.Pattern;

/**
 * Players' own card art: one uploaded picture per card name and account, in db/card_art.db (SQLite), next to the other
 * server databases and in the same backups. playmat-platform's card_art.rs uses the same file with the same rules.
 * <p>
 * A picture's id is the SHA-256 of its bytes, so its address never changes meaning and browsers keep it for good. Two
 * cards (or players) with the same picture share it, and it goes when the last of them lets go of it.
 */
public final class CardArtStore implements AutoCloseable {

    private static final Logger logger = Logger.getLogger(CardArtStore.class);

    public static final int MAX_BYTES = PictureCheck.MAX_BYTES;
    /** pictures one account can keep */
    public static final int MAX_PICTURES = 200;
    /** uploads the staff list shows, newest first */
    static final int MAX_LISTED = 500;
    private static final int MAX_CARD_CHARS = 200;
    private static final Pattern PICTURE_ID = Pattern.compile("[0-9a-f]{64}");
    private static final String DEFAULT_URL = "jdbc:sqlite:./db/card_art.db";

    // as in card_art.rs
    private static final String[] SCHEMA = {
            "CREATE TABLE IF NOT EXISTS card_art (account TEXT NOT NULL COLLATE NOCASE, card TEXT NOT NULL,"
                    + " picture TEXT NOT NULL, full_card INTEGER NOT NULL, updated_at INTEGER NOT NULL, PRIMARY KEY (account, card))",
            "CREATE INDEX IF NOT EXISTS card_art_by_picture ON card_art (picture)",
            "CREATE TABLE IF NOT EXISTS pictures (id TEXT PRIMARY KEY, type TEXT NOT NULL, bytes BLOB NOT NULL)"
    };
    private static final String COLUMNS = "SELECT a.account, a.card, a.picture, a.full_card, a.updated_at, length(p.bytes)"
            + " FROM card_art a JOIN pictures p ON p.id = a.picture";

    private static volatile CardArtStore instance;

    private final Connection connection;

    /** A picture's file. */
    public static final class Picture {
        public final String type;
        public final byte[] bytes;

        Picture(String type, byte[] bytes) {
            this.type = type;
            this.bytes = bytes;
        }
    }

    public CardArtStore(String jdbcUrl) throws SQLException {
        connection = DriverManager.getConnection(jdbcUrl);
        try (Statement statement = connection.createStatement()) {
            statement.execute("PRAGMA busy_timeout = 10000");
            for (String sql : SCHEMA) {
                statement.execute(sql);
            }
        }
    }

    public static CardArtStore get() {
        CardArtStore current = instance;
        if (current == null) {
            synchronized (CardArtStore.class) {
                current = instance;
                if (current == null) {
                    new File("db").mkdirs();
                    try {
                        current = new CardArtStore(DEFAULT_URL);
                    } catch (SQLException | LinkageError e) {
                        logger.error("Card art database can't be opened", e);
                        throw new IllegalStateException("Card art can't be stored on this server right now");
                    }
                    instance = current;
                }
            }
        }
        return current;
    }

    /** For tests: use this store instead of db/card_art.db (null goes back to it). */
    public static void use(CardArtStore store) {
        instance = store;
    }

    /**
     * Keeps a picture for a card, in place of the account's earlier one.
     *
     * @throws IllegalArgumentException why it can't be kept, for the player
     */
    public synchronized CardArt upload(String account, String card, byte[] bytes, boolean fullCard, long now) throws SQLException {
        CardArt art = new CardArt();
        art.card = card == null ? "" : card.trim();
        if (art.card.isEmpty() || art.card.length() > MAX_CARD_CHARS || art.card.chars().anyMatch(Character::isISOControl)) {
            throw new IllegalArgumentException("Which card is the picture for?");
        }
        String type = PictureCheck.type(bytes);
        art.picture = id(bytes);
        art.fullCard = fullCard;
        art.size = bytes.length;
        art.updatedAt = now;
        transaction(() -> {
            try (PreparedStatement count = prepare("SELECT COUNT(*) FROM card_art WHERE account = ? AND card <> ?", account, art.card);
                 ResultSet rows = count.executeQuery()) {
                if (rows.next() && rows.getInt(1) >= MAX_PICTURES) {
                    throw new IllegalArgumentException("An account can keep up to " + MAX_PICTURES + " pictures. Remove one first.");
                }
            }
            String before = pictureOf(account, art.card);
            try (PreparedStatement insert = prepare("INSERT OR IGNORE INTO pictures (id, type, bytes) VALUES (?, ?, ?)", art.picture, type, bytes)) {
                insert.executeUpdate();
            }
            try (PreparedStatement insert = prepare("INSERT OR REPLACE INTO card_art (account, card, picture, full_card, updated_at)"
                    + " VALUES (?, ?, ?, ?, ?)", account, art.card, art.picture, fullCard ? 1 : 0, now)) {
                insert.executeUpdate();
            }
            dropUnused(before);
            return null;
        });
        return art;
    }

    /** @return false when the account has no picture for the card */
    public synchronized boolean remove(String account, String card) throws SQLException {
        String name = card == null ? "" : card.trim();
        return transaction(() -> {
            String before = pictureOf(account, name);
            if (before == null) {
                return false;
            }
            try (PreparedStatement delete = prepare("DELETE FROM card_art WHERE account = ? AND card = ?", account, name)) {
                delete.executeUpdate();
            }
            dropUnused(before);
            return true;
        });
    }

    /** Everything the account uploaded, gone for good. */
    public synchronized void deleteUser(String account) throws SQLException {
        transaction(() -> {
            try (PreparedStatement delete = prepare("DELETE FROM card_art WHERE account = ?", account)) {
                delete.executeUpdate();
            }
            try (Statement delete = connection.createStatement()) {
                delete.executeUpdate("DELETE FROM pictures WHERE id NOT IN (SELECT picture FROM card_art)");
            }
            return null;
        });
    }

    /** An account's pictures by card name. */
    public synchronized List<CardArt> of(String account) throws SQLException {
        try (PreparedStatement select = prepare(COLUMNS + " WHERE a.account = ? ORDER BY a.card", account)) {
            return read(select, false);
        }
    }

    /** For staff: the newest uploads, of one account or (empty) of everyone. */
    public synchronized List<CardArt> listed(String account) throws SQLException {
        String name = account == null ? "" : account.trim();
        try (PreparedStatement select = prepare(COLUMNS + " WHERE ? = '' OR a.account = ? ORDER BY a.updated_at DESC, a.account, a.card LIMIT "
                + MAX_LISTED, name, name)) {
            return read(select, true);
        }
    }

    /** @return null when there is no such picture (any more) */
    public synchronized Picture picture(String id) throws SQLException {
        if (id == null || !PICTURE_ID.matcher(id).matches()) {
            return null;
        }
        try (PreparedStatement select = prepare("SELECT type, bytes FROM pictures WHERE id = ?", id);
             ResultSet rows = select.executeQuery()) {
            return rows.next() ? new Picture(rows.getString(1), rows.getBytes(2)) : null;
        }
    }

    private static List<CardArt> read(PreparedStatement select, boolean withAccount) throws SQLException {
        List<CardArt> found = new ArrayList<>();
        try (ResultSet rows = select.executeQuery()) {
            while (rows.next()) {
                CardArt art = new CardArt();
                art.account = withAccount ? rows.getString(1) : null;
                art.card = rows.getString(2);
                art.picture = rows.getString(3);
                art.fullCard = rows.getInt(4) != 0;
                art.updatedAt = rows.getLong(5);
                art.size = rows.getInt(6);
                found.add(art);
            }
        }
        return found;
    }

    private String pictureOf(String account, String card) throws SQLException {
        try (PreparedStatement select = prepare("SELECT picture FROM card_art WHERE account = ? AND card = ?", account, card);
             ResultSet rows = select.executeQuery()) {
            return rows.next() ? rows.getString(1) : null;
        }
    }

    private void dropUnused(String picture) throws SQLException {
        if (picture == null) {
            return;
        }
        try (PreparedStatement delete = prepare("DELETE FROM pictures WHERE id = ? AND NOT EXISTS (SELECT 1 FROM card_art WHERE picture = ?)",
                picture, picture)) {
            delete.executeUpdate();
        }
    }

    private PreparedStatement prepare(String sql, Object... values) throws SQLException {
        PreparedStatement statement = connection.prepareStatement(sql);
        for (int i = 0; i < values.length; i++) {
            if (values[i] instanceof byte[]) {
                statement.setBytes(i + 1, (byte[]) values[i]);
            } else {
                statement.setObject(i + 1, values[i]);
            }
        }
        return statement;
    }

    private interface Work<T> {
        T run() throws SQLException;
    }

    /** IMMEDIATE takes the write lock up front: the Rust gateway may be writing the same file. */
    private <T> T transaction(Work<T> work) throws SQLException {
        execute("BEGIN IMMEDIATE");
        boolean done = false;
        try {
            T result = work.run();
            execute("COMMIT");
            done = true;
            return result;
        } finally {
            if (!done) {
                execute("ROLLBACK");
            }
        }
    }

    private void execute(String sql) throws SQLException {
        try (Statement statement = connection.createStatement()) {
            statement.execute(sql);
        }
    }

    static String id(byte[] bytes) {
        try {
            StringBuilder hex = new StringBuilder(64);
            for (byte b : MessageDigest.getInstance("SHA-256").digest(bytes)) {
                hex.append(String.format("%02x", b));
            }
            return hex.toString();
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }

    @Override
    public synchronized void close() throws SQLException {
        connection.close();
    }
}
