package mage.server.platform;

import mage.cards.Card;
import mage.cards.decks.CommanderBrackets;
import mage.cards.decks.Constructed;
import mage.cards.decks.DeckValidator;
import mage.cards.decks.DeckValidatorFactory;
import mage.cards.repository.CardCriteria;
import mage.cards.repository.CardInfo;
import mage.cards.repository.CardRepository;
import mage.cards.repository.ExpansionInfo;
import mage.cards.repository.ExpansionRepository;
import mage.constants.CardType;
import mage.constants.Rarity;
import mage.constants.SubType;
import mage.constants.SuperType;
import mage.filter.FilterMana;
import mage.filter.predicate.card.CardTextPredicate;
import mage.server.websocket.rpc.JsonCodec;
import mage.server.websocket.service.CardSearchService;
import mage.view.CardView;
import org.apache.log4j.Logger;

import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.zip.Deflater;

/**
 * Writes the card catalog the Rust platform service answers card lookups from (docs/RustMigration.md phase 2,
 * docs/rust/Catalog.md): every printing's view as the bridge sends it, the name and set-and-number indexes as the
 * card repository resolves them, the set lists, and every card row with what card search filters on.
 * <p>
 * {@code -Dxmage.catalog.export=<file>}: written after startup when the file is missing or was made from other card
 * data, to a temporary file first and then moved in place, so a reader sees the old file or the new one.
 */
public final class CatalogExport {

    private static final Logger logger = Logger.getLogger(CatalogExport.class);

    public static final String PROP = "xmage.catalog.export";
    public static final int VERSION = 5;

    private CatalogExport() {
    }

    /** the stamp a catalog made from the current card data carries */
    static String stamp() {
        return VERSION + ":" + CardRepository.instance.getContentVersionFromDB() + ":"
                + CardRepository.instance.getContentVersionConstant() + ":" + ExpansionRepository.instance.getContentVersionFromDB()
                + ":" + formatsDigest();
    }

    /** the formats' rules change without the card data changing (Standard rotates by date): they're in the stamp */
    static String formatsDigest() {
        StringBuilder all = new StringBuilder();
        for (String format : DeckValidatorFactory.instance.getDeckTypes()) {
            DeckValidator validator = DeckValidatorFactory.instance.createDeckValidator(format);
            all.append(format).append('|').append(validator == null ? "" : validator.getClass().getName());
            if (validator instanceof Constructed) {
                Constructed constructed = (Constructed) validator;
                all.append('|').append(constructed.getSetCodes());
                for (String list : new String[]{"banned", "restricted", "singleCards", "rarities"}) {
                    List<String> names = new java.util.ArrayList<>();
                    field(constructed, list).forEach(name -> names.add(String.valueOf(name)));
                    java.util.Collections.sort(names);
                    all.append('|').append(names);
                }
                for (String list : new String[]{"bannedCommander", "bannedPartner", "bannedCompanion"}) {
                    List<String> names = new java.util.ArrayList<>();
                    optionalField(constructed, list).forEach(name -> names.add(String.valueOf(name)));
                    java.util.Collections.sort(names);
                    all.append('|').append(names);
                }
            }
            all.append('\n');
        }
        for (String group : CommanderBrackets.getGroupNames()) {
            all.append("bracket:").append(group);
            for (int level = 0; level <= CommanderBrackets.MAX_LEVEL; level++) {
                all.append(':').append(CommanderBrackets.getMaxCards(group, level));
            }
            all.append('\n');
        }
        List<String> gameChangers = new java.util.ArrayList<>(CommanderBrackets.getGameChangers());
        java.util.Collections.sort(gameChangers);
        all.append("gameChangers|").append(gameChangers).append('\n');
        List<String> fastMana = new java.util.ArrayList<>(CommanderBrackets.getFastManaGameChangers());
        java.util.Collections.sort(fastMana);
        all.append("fastManaGameChangers|").append(fastMana).append('\n');
        return Integer.toHexString(all.toString().hashCode());
    }

    /** Exports when {@link #PROP} is set and the file is out of date; the background thread unless {@code now}. */
    public static void startIfAsked(boolean now) {
        String path = System.getProperty(PROP);
        if (path == null || path.trim().isEmpty()) {
            return;
        }
        Runnable export = () -> {
            try {
                exportIfStale(new File(path.trim()));
            } catch (Exception e) {
                logger.error("Catalog export to " + path + " failed", e);
            }
        };
        if (now) {
            export.run();
        } else {
            Thread thread = new Thread(export, "Catalog export");
            thread.setDaemon(true);
            thread.setPriority(Thread.MIN_PRIORITY);
            thread.start();
        }
    }

    static boolean exportIfStale(File file) throws SQLException, java.io.IOException {
        String stamp = stamp();
        if (file.exists() && stamp.equals(readStamp(file))) {
            logger.info("Catalog " + file + " is current");
            return false;
        }
        long started = System.currentTimeMillis();
        File parent = file.getAbsoluteFile().getParentFile();
        if (parent != null && !parent.exists() && !parent.mkdirs()) {
            throw new java.io.IOException("Can't create " + parent);
        }
        File temp = new File(file.getPath() + ".tmp");
        Files.deleteIfExists(temp.toPath());
        int printings = write(temp, stamp);
        Files.move(temp.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
        logger.info("Catalog " + file + ": " + printings + " printings in " + (System.currentTimeMillis() - started) + " ms");
        return true;
    }

    static String readStamp(File file) {
        try (Connection db = DriverManager.getConnection("jdbc:sqlite:" + file.getPath());
             Statement query = db.createStatement();
             ResultSet row = query.executeQuery("SELECT value FROM meta WHERE key = 'stamp'")) {
            return row.next() ? row.getString(1) : null;
        } catch (SQLException e) {
            return null;
        }
    }

    /** the database ignores case: the catalog's keys are lower case, and Rust lowers what it looks up */
    static String lower(String text) {
        return text.toLowerCase(Locale.ROOT);
    }

    private static String key(CardInfo info) {
        return info.getSetCode() + "|" + info.getCardNumber() + "|" + info.getName();
    }

    static int write(File file, String stamp) throws SQLException {
        try (Connection db = DriverManager.getConnection("jdbc:sqlite:" + file.getPath())) {
            try (Statement ddl = db.createStatement()) {
                ddl.execute("PRAGMA journal_mode = OFF");
                ddl.execute("PRAGMA synchronous = OFF");
                ddl.execute("CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL)");
                // rarity, extra deck, and whether its rules count for Commander brackets (mass land destruction,
                // extra turns): what deck validation needs of a card
                ddl.execute("CREATE TABLE printings (id INTEGER PRIMARY KEY, set_code TEXT NOT NULL, card_number TEXT NOT NULL,"
                        + " name TEXT NOT NULL, view BLOB NOT NULL, rarity TEXT NOT NULL, extra_deck INTEGER NOT NULL,"
                        + " mass_land_destruction INTEGER NOT NULL, extra_turn INTEGER NOT NULL,"
                        + " identity INTEGER NOT NULL, commander_flags INTEGER NOT NULL)");
                ddl.execute("CREATE TABLE exact (set_code TEXT NOT NULL, card_number TEXT NOT NULL, printing INTEGER NOT NULL,"
                        + " PRIMARY KEY (set_code, card_number))");
                ddl.execute("CREATE TABLE names (query TEXT NOT NULL, kind INTEGER NOT NULL, position INTEGER NOT NULL,"
                        + " printing INTEGER NOT NULL, PRIMARY KEY (query, kind, position))");
                ddl.execute("CREATE TABLE sets (code TEXT PRIMARY KEY, standard_legal INTEGER NOT NULL, release_date INTEGER NOT NULL)");
                ddl.execute("CREATE TABLE results (method TEXT PRIMARY KEY, json TEXT NOT NULL)");
                // searchCards: the rows a search can return, in the database's row order (CardCriteria.stableOrder)
                ddl.execute("CREATE TABLE cards (ord INTEGER PRIMARY KEY, printing INTEGER NOT NULL, name_rank INTEGER NOT NULL,"
                        + " name TEXT NOT NULL, set_code TEXT NOT NULL, card_number TEXT NOT NULL, card_number_int INTEGER NOT NULL,"
                        + " rarity TEXT NOT NULL, types TEXT, subtypes TEXT, supertypes TEXT, mana_value INTEGER NOT NULL,"
                        + " colors INTEGER NOT NULL, identity INTEGER NOT NULL, various_art INTEGER NOT NULL,"
                        + " double_faced INTEGER NOT NULL, modal_double_faced INTEGER NOT NULL,"
                        + " search_names TEXT NOT NULL, search_rules TEXT NOT NULL, search_types TEXT NOT NULL)");
                // enum constants as searchCards' JSON names them: kind, name, the text the database matches, included
                ddl.execute("CREATE TABLE enums (kind TEXT NOT NULL, position INTEGER NOT NULL, name TEXT NOT NULL,"
                        + " text TEXT NOT NULL, include_in_search INTEGER NOT NULL, PRIMARY KEY (kind, position))");
                // the sets a constructed format allows (a search with that format is limited to them)
                ddl.execute("CREATE TABLE format_sets (format TEXT NOT NULL, position INTEGER NOT NULL, set_code TEXT NOT NULL,"
                        + " PRIMARY KEY (format, position))");
                // deckValidate: plain = validates as Constructed does (its rules are these tables); others stay in Java
                ddl.execute("CREATE TABLE formats (name TEXT PRIMARY KEY, plain INTEGER NOT NULL, title TEXT,"
                        + " short_name TEXT, deck_min INTEGER, sideboard_min INTEGER)");
                // banned, restricted and single cards, and the rarities a plain format allows
                ddl.execute("CREATE TABLE format_cards (format TEXT NOT NULL, list TEXT NOT NULL, position INTEGER NOT NULL,"
                        + " name TEXT NOT NULL, PRIMARY KEY (format, list, position))");
                // Commander brackets: the Game Changers and the two-card combos ("card1@card2")
                ddl.execute("CREATE TABLE brackets (list TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (list, value))");
                // Limited / Draft booster set metadata and registered draft cubes (v5)
                ddl.execute("CREATE TABLE booster_sets (code TEXT PRIMARY KEY, name TEXT NOT NULL, has_boosters INTEGER NOT NULL,"
                        + " num_common INTEGER NOT NULL, num_uncommon INTEGER NOT NULL, num_rare INTEGER NOT NULL,"
                        + " num_land INTEGER NOT NULL, ratio_mythic REAL NOT NULL, has_basic_lands INTEGER NOT NULL)");
                ddl.execute("CREATE TABLE cubes (name TEXT PRIMARY KEY, cards_json TEXT NOT NULL)");
            }
            db.setAutoCommit(false);
            List<CardInfo> all = CardRepository.instance.findCards(new CardCriteria().stableOrder());
            byte[] dictionary = dictionary(all);
            // by lower case: the database finds the same printings whatever the case
            Map<String, String> queries = new java.util.LinkedHashMap<>();
            Printings printings;
            try (PreparedStatement insert = db.prepareStatement("INSERT INTO printings VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
                printings = new Printings(insert, dictionary);
                for (CardInfo info : all) {
                    printings.id(info);
                    queries.putIfAbsent(lower(info.getName()), info.getName());
                    for (String other : new String[]{info.getFlipCardName(),
                            info.getSpellOptionCardName(), info.getDoubleFacedSecondSideName()}) {
                        if (other != null && !other.isEmpty()) {
                            queries.putIfAbsent(lower(other), other);
                        }
                    }
                    if (info.getName().contains(" // ")) {
                        for (String half : info.getName().split(" // ")) {
                            queries.putIfAbsent(lower(half), half);
                        }
                    }
                }
                insert.executeBatch();

                // set and number as findCard resolves them (the main side first)
                try (PreparedStatement exact = db.prepareStatement("INSERT INTO exact VALUES (?, ?, ?)")) {
                    for (String setAndNumber : CardRepository.instance.getSetAndNumberKeys()) {
                        // lower case, as the database compares them
                        String[] parts = setAndNumber.split("\t", 2);
                        CardInfo info = CardRepository.instance.findCard(parts[0], parts[1]);
                        if (info == null) {
                            continue;
                        }
                        exact.setString(1, parts[0]);
                        exact.setString(2, parts[1]);
                        exact.setInt(3, printings.id(info));
                        exact.addBatch();
                    }
                    insert.executeBatch();
                    exact.executeBatch();
                }

                // kind 0: findCards(query), what a name lookup gets; kind 1: printings named exactly that, what the
                // first half of an unknown "A // B" falls back to (any name a card or one of its halves has); kind 2:
                // the printing findPreferredCoreExpansionCard(query) picks, what a deck that only names a card gets
                try (PreparedStatement names = db.prepareStatement("INSERT INTO names VALUES (?, ?, ?, ?)")) {
                    for (String query : queries.values()) {
                        names(names, printings, query, 0, CardRepository.instance.findCards(query));
                        CardInfo preferred = CardRepository.instance.findPreferredCoreExpansionCard(query, "");
                        if (preferred != null) {
                            names(names, printings, query, 2, java.util.Collections.singletonList(preferred));
                        }
                    }
                    for (String name : queries.values()) {
                        names(names, printings, name, 1, CardRepository.instance.findCardsNamed(name));
                    }
                    insert.executeBatch();
                    names.executeBatch();
                }
            }
            try (PreparedStatement sets = db.prepareStatement("INSERT INTO sets VALUES (?, ?, ?)")) {
                for (ExpansionInfo set : ExpansionRepository.instance.getAll()) {
                    sets.setString(1, set.getCode());
                    sets.setInt(2, set.getType().isStandardLegal() ? 1 : 0);
                    sets.setLong(3, set.getReleaseDate() == null ? 0L : set.getReleaseDate().getTime());
                    sets.addBatch();
                }
                sets.executeBatch();
            }
            cards(db, printings, all);
            enums(db);
            formats(db);
            boostersAndCubes(db);
            CardSearchService search = new CardSearchService();
            try (PreparedStatement results = db.prepareStatement("INSERT INTO results VALUES (?, ?)")) {
                results.setString(1, "getExpansionSets");
                results.setString(2, JsonCodec.GSON.toJson(search.expansionSets()));
                results.addBatch();
                results.setString(1, "getBasicLandSets");
                results.setString(2, JsonCodec.GSON.toJson(search.basicLandSets()));
                results.addBatch();
                results.setString(1, "getDeckTypes");
                results.setString(2, JsonCodec.GSON.toJson(DeckValidatorFactory.instance.getDeckTypes()));
                results.addBatch();
                results.setString(1, "getDraftCubes");
                results.setString(2, JsonCodec.GSON.toJson(mage.server.draft.CubeFactory.instance.getDraftCubes()));
                results.addBatch();
                results.executeBatch();
            }
            try (PreparedStatement meta = db.prepareStatement("INSERT INTO meta VALUES (?, ?)")) {
                meta.setString(1, "stamp");
                meta.setString(2, stamp);
                meta.addBatch();
                meta.setString(1, "exportedAt");
                meta.setString(2, String.valueOf(System.currentTimeMillis()));
                meta.addBatch();
                // views are raw deflate with this preset dictionary
                meta.setString(1, "viewDictionary");
                meta.setBytes(2, dictionary);
                meta.addBatch();
                meta.executeBatch();
            }
            db.commit();
            return printings.count();
        }
    }

    private static void boostersAndCubes(Connection db) throws SQLException {
        try (PreparedStatement ps = db.prepareStatement("INSERT OR REPLACE INTO booster_sets VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
            for (mage.cards.ExpansionSet set : mage.cards.Sets.getInstance().values()) {
                ps.setString(1, set.getCode());
                ps.setString(2, set.getName());
                ps.setInt(3, set.hasBoosters() ? 1 : 0);
                ps.setInt(4, intField(set, "numBoosterCommon", 10));
                ps.setInt(5, intField(set, "numBoosterUncommon", 3));
                ps.setInt(6, intField(set, "numBoosterRare", 1));
                ps.setInt(7, intField(set, "numBoosterLands", 1));
                ps.setDouble(8, doubleField(set, "ratioBoosterMythic", 8.0));
                ps.setInt(9, set.hasBasicLands() ? 1 : 0);
                ps.addBatch();
            }
            ps.executeBatch();
        }
        try (PreparedStatement ps = db.prepareStatement("INSERT OR REPLACE INTO cubes VALUES (?, ?)")) {
            for (String cubeName : mage.server.draft.CubeFactory.instance.getDraftCubes()) {
                try {
                    mage.game.draft.DraftCube cube = mage.server.draft.CubeFactory.instance.createDraftCube(cubeName);
                    if (cube == null) {
                        continue;
                    }
                    List<String> names = new java.util.ArrayList<>();
                    for (mage.game.draft.DraftCube.CardIdentity ci : cube.getCubeCards()) {
                        if (ci != null && ci.getName() != null) {
                            names.add(ci.getName());
                        }
                    }
                    ps.setString(1, cubeName);
                    ps.setString(2, JsonCodec.GSON.toJson(names));
                    ps.addBatch();
                } catch (RuntimeException ignore) {
                }
            }
            ps.executeBatch();
        }
    }

    private static int intField(Object target, String name, int fallback) {
        for (Class<?> c = target.getClass(); c != null; c = c.getSuperclass()) {
            try {
                java.lang.reflect.Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.getInt(target);
            } catch (NoSuchFieldException ignored) {
            } catch (IllegalAccessException e) {
                return fallback;
            }
        }
        return fallback;
    }

    private static double doubleField(Object target, String name, double fallback) {
        for (Class<?> c = target.getClass(); c != null; c = c.getSuperclass()) {
            try {
                java.lang.reflect.Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                return f.getDouble(target);
            } catch (NoSuchFieldException ignored) {
            } catch (IllegalAccessException e) {
                return fallback;
            }
        }
        return fallback;
    }

    /**
     * Every row card search can return ({@code all}, the database's row order), with the columns CardCriteria filters
     * on and the texts CardTextPredicate looks in, lower case (Rust makes the ", " → " " form it also searches when a
     * token has a space).
     * {@code name_rank} is the row's place when sorted by name, as the database sorts it.
     */
    private static void cards(Connection db, Printings printings, List<CardInfo> all) throws SQLException {
        Map<String, java.util.ArrayDeque<Integer>> ords = new HashMap<>();
        for (int i = 0; i < all.size(); i++) {
            ords.computeIfAbsent(key(all.get(i)), k -> new java.util.ArrayDeque<>()).add(i);
        }
        // equal names sort by row order, so the n-th row of a key in one list is its n-th row in the other
        int[] rank = new int[all.size()];
        List<CardInfo> byName = CardRepository.instance.findCards(new CardCriteria().setOrderBy("name").stableOrder());
        for (int i = 0; i < byName.size(); i++) {
            java.util.ArrayDeque<Integer> left = ords.get(key(byName.get(i)));
            if (left == null || left.isEmpty()) {
                throw new IllegalStateException("card rows changed during the export");
            }
            rank[left.poll()] = i;
        }
        try (PreparedStatement insert = db.prepareStatement("INSERT INTO cards VALUES"
                + " (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")) {
            for (int i = 0; i < all.size(); i++) {
                CardInfo info = all.get(i);
                Card card = info.createMockCard();
                int c = 1;
                insert.setInt(c++, i);
                insert.setInt(c++, printings.id(info));
                insert.setInt(c++, rank[i]);
                insert.setString(c++, info.getName());
                insert.setString(c++, info.getSetCode());
                insert.setString(c++, info.getCardNumber());
                insert.setInt(c++, info.getCardNumberAsInt());
                insert.setString(c++, info.getRarity() == null ? "" : info.getRarity().name());
                insert.setString(c++, column(info, "types"));
                insert.setString(c++, column(info, "subtypes"));
                insert.setString(c++, column(info, "supertypes"));
                insert.setInt(c++, info.getManaValue());
                mage.ObjectColor color = info.getColor();
                insert.setInt(c++, (color.isWhite() ? 1 : 0) | (color.isBlue() ? 2 : 0) | (color.isBlack() ? 4 : 0)
                        | (color.isRed() ? 8 : 0) | (color.isGreen() ? 16 : 0));
                FilterMana identity = card.getColorIdentity();
                insert.setInt(c++, (identity.isWhite() ? 1 : 0) | (identity.isBlue() ? 2 : 0) | (identity.isBlack() ? 4 : 0)
                        | (identity.isRed() ? 8 : 0) | (identity.isGreen() ? 16 : 0));
                insert.setInt(c++, "true".equals(column(info, "variousArt")) ? 1 : 0);
                insert.setInt(c++, info.isDoubleFacedCard() ? 1 : 0);
                insert.setInt(c++, info.isModalDoubleFacedCard() ? 1 : 0);
                insert.setString(c++, searchText(CardTextPredicate.namesText(card)));
                insert.setString(c++, searchText(CardTextPredicate.rulesText(card, null)));
                insert.setString(c++, searchText(CardTextPredicate.typesText(card, null)));
                insert.addBatch();
                if (i % 2000 == 1999) {
                    insert.executeBatch();
                }
            }
            insert.executeBatch();
        }
    }

    static String searchText(String text) {
        return text.toLowerCase(Locale.ENGLISH);
    }

    /** a column as the database has it (what LIKE matches), read through the field ORMLite maps */
    private static String column(CardInfo info, String field) {
        try {
            java.lang.reflect.Field f = CardInfo.class.getDeclaredField(field);
            f.setAccessible(true);
            Object value = f.get(info);
            return value == null ? null : value.toString();
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void enums(Connection db) throws SQLException {
        try (PreparedStatement insert = db.prepareStatement("INSERT INTO enums VALUES (?, ?, ?, ?, ?)")) {
            int i = 0;
            for (CardType type : CardType.values()) {
                enumRow(insert, "CardType", i++, type.name(), type.name(), type.isIncludeInSearch());
            }
            i = 0;
            for (SuperType type : SuperType.values()) {
                enumRow(insert, "SuperType", i++, type.name(), type.name(), true);
            }
            i = 0;
            for (SubType type : SubType.values()) {
                enumRow(insert, "SubType", i++, type.name(), type.toString(), true);
            }
            i = 0;
            for (Rarity rarity : Rarity.values()) {
                enumRow(insert, "Rarity", i++, rarity.name(), rarity.name(), true);
            }
            insert.executeBatch();
        }
    }

    private static void enumRow(PreparedStatement insert, String kind, int position, String name, String text,
                                boolean includeInSearch) throws SQLException {
        insert.setString(1, kind);
        insert.setInt(2, position);
        insert.setString(3, name);
        insert.setString(4, text);
        insert.setInt(5, includeInSearch ? 1 : 0);
        insert.addBatch();
    }

    private static void formats(Connection db) throws SQLException {
        try (PreparedStatement formats = db.prepareStatement("INSERT INTO formats VALUES (?, ?, ?, ?, ?, ?)");
             PreparedStatement sets = db.prepareStatement("INSERT INTO format_sets VALUES (?, ?, ?)");
             PreparedStatement cards = db.prepareStatement("INSERT INTO format_cards VALUES (?, ?, ?, ?)")) {
            for (String format : DeckValidatorFactory.instance.getDeckTypes()) {
                DeckValidator validator = DeckValidatorFactory.instance.createDeckValidator(format);
                boolean plain = validator instanceof Constructed && isPlainConstructed(validator.getClass());
                formats.setString(1, format);
                formats.setInt(2, plain ? 1 : 0);
                formats.setString(3, validator == null ? null : validator.getName());
                formats.setString(4, validator == null ? null : validator.getShortName());
                formats.setObject(5, validator == null ? null : validator.getDeckMinSize());
                formats.setObject(6, validator == null ? null : validator.getSideboardMinSize());
                formats.addBatch();
                if (!(validator instanceof Constructed)) {
                    continue;
                }
                Constructed constructed = (Constructed) validator;
                int position = 0;
                for (String code : constructed.getSetCodes() == null ? java.util.Collections.<String>emptyList() : constructed.getSetCodes()) {
                    sets.setString(1, format);
                    sets.setInt(2, position++);
                    sets.setString(3, code);
                    sets.addBatch();
                }
                formatCards(cards, format, "banned", field(constructed, "banned"));
                formatCards(cards, format, "restricted", field(constructed, "restricted"));
                formatCards(cards, format, "single", field(constructed, "singleCards"));
                List<String> rarities = new java.util.ArrayList<>();
                for (Object rarity : field(constructed, "rarities")) {
                    rarities.add(((Rarity) rarity).name());
                }
                formatCards(cards, format, "rarity", rarities);
                formatCards(cards, format, "banned_commander", optionalField(constructed, "bannedCommander"));
                formatCards(cards, format, "banned_partner", optionalField(constructed, "bannedPartner"));
                formatCards(cards, format, "banned_companion", optionalField(constructed, "bannedCompanion"));
            }
            formats.executeBatch();
            sets.executeBatch();
            cards.executeBatch();
        }
        try (PreparedStatement brackets = db.prepareStatement("INSERT INTO brackets VALUES (?, ?)")) {
            for (String card : CommanderBrackets.getGameChangers()) {
                brackets.setString(1, "gameChangers");
                brackets.setString(2, card);
                brackets.addBatch();
            }
            for (String card : CommanderBrackets.getFastManaGameChangers()) {
                brackets.setString(1, "fastManaGameChangers");
                brackets.setString(2, card);
                brackets.addBatch();
            }
            for (String combo : CommanderBrackets.getInfiniteCombos()) {
                brackets.setString(1, "combos");
                brackets.setString(2, combo);
                brackets.addBatch();
            }
            brackets.executeBatch();
        }
    }

    /** a format whose validation is Constructed's, unchanged: its rules are only its lists */
    static boolean isPlainConstructed(Class<?> type) {
        String[][] methods = {{"validate", "mage.cards.decks.Deck"}, {"getDeckMinSize"}, {"getSideboardMinSize"},
                {"getEdhPowerLevel", "mage.cards.decks.Deck", "java.util.List", "java.util.List"},
                {"legalRarity", "mage.cards.Card"}, {"isSetAllowed", "java.lang.String"}, {"legalSets", "mage.cards.Card"},
                {"checkCounts", "int", "java.util.Map"}, {"countCards", "java.util.Map", "java.util.Collection"}};
        for (String[] method : methods) {
            Class<?> declaring = declaringClass(type, method);
            if (declaring != Constructed.class && declaring != DeckValidator.class) {
                return false;
            }
        }
        return true;
    }

    private static Class<?> declaringClass(Class<?> type, String[] method) {
        for (Class<?> c = type; c != null; c = c.getSuperclass()) {
            for (java.lang.reflect.Method m : c.getDeclaredMethods()) {
                if (!m.getName().equals(method[0]) || m.getParameterCount() != method.length - 1) {
                    continue;
                }
                boolean same = true;
                for (int i = 1; i < method.length; i++) {
                    same &= m.getParameterTypes()[i - 1].getName().equals(method[i]);
                }
                if (same) {
                    return c;
                }
            }
        }
        return null;
    }

    private static java.util.Collection<?> field(Constructed validator, String name) {
        try {
            java.lang.reflect.Field f = Constructed.class.getDeclaredField(name);
            f.setAccessible(true);
            return (java.util.Collection<?>) f.get(validator);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static java.util.Collection<?> optionalField(Object target, String name) {
        for (Class<?> c = target.getClass(); c != null; c = c.getSuperclass()) {
            try {
                java.lang.reflect.Field f = c.getDeclaredField(name);
                f.setAccessible(true);
                Object v = f.get(target);
                return v instanceof java.util.Collection<?> ? (java.util.Collection<?>) v : java.util.Collections.emptyList();
            } catch (NoSuchFieldException ignored) {
                // continue walking superclasses
            } catch (ReflectiveOperationException e) {
                throw new IllegalStateException(e);
            }
        }
        return java.util.Collections.emptyList();
    }

    private static int commanderFlags(Card card) {
        int flags = 0;
        if (card.isLegendary()) flags |= 1;
        if (card.hasCardTypeForDeckbuilding(CardType.CREATURE)) flags |= 1 << 1;
        if (card.hasCardTypeForDeckbuilding(CardType.PLANESWALKER)) flags |= 1 << 2;
        if (card.hasSubTypeForDeckbuilding(SubType.VEHICLE)) flags |= 1 << 3;
        if (card.getAbilities().contains(mage.abilities.common.CanBeYourCommanderAbility.getInstance())) flags |= 1 << 4;
        if (card.getAbilities().stream().anyMatch(mage.abilities.keyword.CompanionAbility.class::isInstance)) flags |= 1 << 5;
        if (card.getAbilities().stream().anyMatch(mage.abilities.keyword.PartnerAbility.class::isInstance)) flags |= 1 << 6;
        if (card.hasSubTypeForDeckbuilding(SubType.BACKGROUND)) flags |= 1 << 7;
        if (card.getAbilities().stream().anyMatch(mage.abilities.common.ChooseABackgroundAbility.class::isInstance)) flags |= 1 << 8;
        if (card.getAbilities().stream().anyMatch(mage.abilities.keyword.DoctorsCompanionAbility.class::isInstance)) flags |= 1 << 9;
        if (card.getAbilities().stream().anyMatch(mage.abilities.keyword.RulebreakerAbility.class::isInstance)) flags |= 1 << 10;
        if (mage.abilities.common.CommanderChooseColorAbility.checkCard(card)) flags |= 1 << 11;
        if (card.hasSubTypeForDeckbuilding(SubType.SPACECRAFT)
                && mage.util.CardUtil.castStream(card.getAbilities(), mage.abilities.keyword.StationLevelAbility.class)
                        .anyMatch(mage.abilities.keyword.StationLevelAbility::hasPT)) flags |= 1 << 12;
        if (card.getAbilities().stream().anyMatch(a -> a instanceof mage.abilities.keyword.PartnerWithAbility
                || "PartnerVariantAbility".equals(a.getClass().getSimpleName()))) flags |= 1 << 13;
        if (card.hasCardTypeForDeckbuilding(CardType.INSTANT) || card.hasCardTypeForDeckbuilding(CardType.SORCERY)) flags |= 1 << 14;
        if (card.hasSubTypeForDeckbuilding(SubType.TIME_LORD) && card.hasSubTypeForDeckbuilding(SubType.DOCTOR)) flags |= 1 << 15;
        return flags;
    }

    private static void formatCards(PreparedStatement cards, String format, String list, java.util.Collection<?> names)
            throws SQLException {
        int position = 0;
        for (Object name : names) {
            cards.setString(1, format);
            cards.setString(2, list);
            cards.setInt(3, position++);
            cards.setString(4, name.toString());
            cards.addBatch();
        }
    }

    /**
     * Views of a few printings spread over the database, 32 kB at most (deflate's window): every view shares most
     * of its text with them, so each compresses to about a ninth on its own.
     */
    static byte[] dictionary(List<CardInfo> all) {
        java.io.ByteArrayOutputStream out = new java.io.ByteArrayOutputStream();
        int step = Math.max(1, all.size() / 24);
        for (int i = 0; i < all.size(); i += step) {
            byte[] view = view(all.get(i));
            out.write(view, 0, view.length);
        }
        byte[] bytes = out.toByteArray();
        return Arrays.copyOfRange(bytes, Math.max(0, bytes.length - 32768), bytes.length);
    }

    static byte[] view(CardInfo info) {
        return JsonCodec.GSON.toJson(new CardView(info.createMockCard())).getBytes(StandardCharsets.UTF_8);
    }

    /** the printings table: one row per printing (set, number and name), numbered from 1 */
    private static final class Printings {

        private final PreparedStatement insert;
        private final byte[] dictionary;
        private final Map<String, Integer> ids = new HashMap<>();
        private final Deflater deflater = new Deflater(Deflater.BEST_COMPRESSION, true);
        private final byte[] buffer = new byte[256 * 1024];

        Printings(PreparedStatement insert, byte[] dictionary) {
            this.insert = insert;
            this.dictionary = dictionary;
        }

        int count() {
            return ids.size();
        }

        int id(CardInfo info) throws SQLException {
            String key = key(info);
            Integer id = ids.get(key);
            if (id != null) {
                return id;
            }
            id = ids.size() + 1;
            ids.put(key, id);
            insert.setInt(1, id);
            insert.setString(2, info.getSetCode());
            insert.setString(3, info.getCardNumber());
            insert.setString(4, info.getName());
            insert.setBytes(5, compress(view(info)));
            insert.setString(6, info.getRarity() == null ? "" : info.getRarity().name());
            insert.setInt(7, info.isExtraDeckCard() ? 1 : 0);
            boolean massLandDestruction = false;
            boolean extraTurn = false;
            for (String rule : info.getRules()) {
                String lower = rule.toLowerCase(Locale.ENGLISH);
                massLandDestruction |= CommanderBrackets.isMassLandDestructionRule(lower);
                extraTurn |= lower.contains("extra turn");
            }
            insert.setInt(8, massLandDestruction ? 1 : 0);
            insert.setInt(9, extraTurn ? 1 : 0);
            Card mock = info.createMockCard();
            FilterMana identity = mock.getColorIdentity();
            int idBits = (identity.isWhite() ? 1 : 0) | (identity.isBlue() ? 2 : 0) | (identity.isBlack() ? 4 : 0)
                    | (identity.isRed() ? 8 : 0) | (identity.isGreen() ? 16 : 0);
            insert.setInt(10, idBits);
            insert.setInt(11, commanderFlags(mock));
            insert.addBatch();
            if (ids.size() % 2000 == 0) {
                insert.executeBatch();
            }
            return id;
        }

        private byte[] compress(byte[] view) {
            deflater.reset();
            deflater.setDictionary(dictionary);
            deflater.setInput(view);
            deflater.finish();
            int length = deflater.deflate(buffer);
            if (!deflater.finished()) {
                throw new IllegalStateException("card view too large: " + view.length + " bytes");
            }
            return Arrays.copyOf(buffer, length);
        }
    }

    private static void names(PreparedStatement names, Printings printings, String query, int kind,
                              List<CardInfo> found) throws SQLException {
        int position = 0;
        for (CardInfo info : found) {
            names.setString(1, lower(query));
            names.setInt(2, kind);
            names.setInt(3, position++);
            names.setInt(4, printings.id(info));
            names.addBatch();
        }
        if (position > 0) {
            names.executeBatch();
        }
    }
}
