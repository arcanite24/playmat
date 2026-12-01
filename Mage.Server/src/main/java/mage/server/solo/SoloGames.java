package mage.server.solo;

import mage.cards.decks.DeckCardLists;
import mage.game.Game;
import mage.game.GameOptions;
import mage.game.GameSnapshot;
import mage.game.Seat;
import mage.game.Table;
import mage.game.match.Match;
import mage.game.match.MatchOptions;
import mage.game.match.MatchPlayer;
import mage.players.PlayerType;
import mage.server.TableController;
import mage.server.career.CareerService;
import mage.server.util.PluginUtil;
import org.apache.log4j.Logger;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.TimeUnit;

/**
 * Solo games against the AI (S002 and S006): every one saves itself at the start of each turn, so it survives a server
 * restart and can be resumed; a free-play game can also be saved on purpose ("save and leave") or forked into a new
 * table from the start of the current turn ("try this turn again").
 * <p>
 * A solo game is one human against one or more AI players, outside tournaments. The latest snapshot is kept in memory
 * and written to {@link SoloStore} on one writer thread; a newer snapshot replaces an older one still waiting to be
 * written. Career games save too, for crash recovery; they can't be kept, and fork once at most (a take-back, which
 * halves the game's pay).
 */
public final class SoloGames {

    private static final Logger logger = Logger.getLogger(SoloGames.class);
    private static final SoloGames INSTANCE = new SoloGames();

    public static final String AUTO = "auto";
    public static final String KEPT = "kept";
    /** saves older than this go */
    public static final long RETENTION_MS = TimeUnit.DAYS.toMillis(30);
    /** a player's newest saves kept; older ones go */
    public static final int SAVES_PER_USER = 20;
    /**
     * a player's newest games whose every turn is kept for what-if lines (S013, S014), for this long. Each turn is a
     * whole game state, about 190 KB, so a game's line is about 3 MB: 10 lines for 30 days grew solo.db by 200 MB a day.
     */
    public static final int LINES_PER_USER = 5;
    public static final long LINE_RETENTION_MS = TimeUnit.DAYS.toMillis(7);
    /** how often listing saves also prunes; the upkeep (mage.server.StoreUpkeep) prunes too */
    private static final long PRUNE_EVERY_MS = TimeUnit.HOURS.toMillis(1);

    /** How a solo table was set up, to set it up again. */
    public static class SavedTable implements Serializable {
        private static final long serialVersionUID = 1L;
        public String user;
        public String title;
        public MatchOptions options;
        public final List<SavedSeat> seats = new ArrayList<>();
        public CareerService.CareerTable career;
        /** the game whose turns this save came from, so resuming carries earlier turns into the new game (#423) */
        public UUID sourceGameId;
    }

    public static class SavedSeat implements Serializable {
        private static final long serialVersionUID = 1L;
        public String name;
        public PlayerType type;
        public int skill;
        public boolean human;
        public DeckCardLists deck;
        public int wins;
        /** the player's id in the saved game */
        public UUID playerId;
    }

    /** A solo table running now. */
    static final class Live {
        final UUID tableId;
        final SavedTable info;
        volatile GameSnapshot latest;
        /** a game the Rust host plays: its line to the latest turn's start (JSON), and that turn, instead of a snapshot */
        volatile String latestLine;
        volatile int latestLineTurn;
        volatile UUID gameId;
        /** kept on purpose: no more writes, and the game ending doesn't remove it */
        volatile boolean kept;
        /** the game's line (its table, for what-ifs) is stored */
        volatile boolean lined;
        /** whether this table started as a "What if" branch, and which turn it started from (#519) */
        volatile boolean whatIf;
        volatile int resumedFromTurn;

        Live(UUID tableId, SavedTable info) {
            this.tableId = tableId;
            this.info = info;
        }
    }

    /**
     * A resume waiting for its new table to start: the saved table and the save it came from: a Java game's snapshot,
     * or a Rust-hosted game's line (which only the host can carry on, docs/rust/GameHost.md "Saves").
     */
    public static final class Resume {
        public final SavedTable info;
        public final GameSnapshot snapshot;
        /** the save to remove once the game is running again; null for a fork */
        public final String saveId;
        /** a hosted game's line to the turn, or null */
        public final String line;
        /** the earlier game whose prior turns (< {@link #fromTurn}) should be carried into the new game (#423) */
        public final UUID sourceGameId;
        public final int fromTurn;

        public Resume(SavedTable info, GameSnapshot snapshot, String saveId) {
            this(info, snapshot, saveId, null, null, 0);
        }

        public Resume(SavedTable info, GameSnapshot snapshot, String saveId, String line) {
            this(info, snapshot, saveId, line, null, 0);
        }

        public Resume(SavedTable info, GameSnapshot snapshot, String saveId, String line, UUID sourceGameId, int fromTurn) {
            this.info = info;
            this.snapshot = snapshot;
            this.saveId = saveId;
            this.line = line;
            this.sourceGameId = sourceGameId;
            this.fromTurn = fromTurn;
        }
    }

    /** what a hosted game's saved turn starts with, before its line (a Java game's is a serialized snapshot) */
    static final String LINE_MAGIC = "PLAYMAT-HOSTED-LINE\n";

    static byte[] lineBytes(String line) {
        return (LINE_MAGIC + line).getBytes(java.nio.charset.StandardCharsets.UTF_8);
    }

    /** a hosted game's line, when the saved bytes are one; null for a Java snapshot */
    static String lineOf(byte[] bytes) {
        byte[] magic = LINE_MAGIC.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        if (bytes == null || bytes.length < magic.length) {
            return null;
        }
        for (int i = 0; i < magic.length; i++) {
            if (bytes[i] != magic[i]) {
                return null;
            }
        }
        return new String(bytes, magic.length, bytes.length - magic.length, java.nio.charset.StandardCharsets.UTF_8);
    }

    /** a saved turn read back: a snapshot or a hosted game's line */
    private static Resume resumeOf(SavedTable info, byte[] bytes, String saveId, UUID sourceGameId, int fromTurn) throws IOException, ClassNotFoundException {
        String line = lineOf(bytes);
        if (line != null) {
            int turn = fromTurn > 0 ? fromTurn : hostedLineTurn(line);
            return new Resume(info, null, saveId, line, sourceGameId, turn);
        }
        GameSnapshot snapshot = GameSnapshot.fromBytes(bytes);
        int turn = fromTurn > 0 ? fromTurn : snapshot.getTurnNum();
        return new Resume(info, snapshot, saveId, null, sourceGameId, turn);
    }

    private static int hostedLineTurn(String line) {
        try {
            com.google.gson.JsonElement el = com.google.gson.JsonParser.parseString(line).getAsJsonObject().get("turn");
            return el != null && el.isJsonPrimitive() ? el.getAsInt() : 0;
        } catch (RuntimeException ignore) {
            return 0;
        }
    }

    private final Map<UUID, Live> live = new ConcurrentHashMap<>();
    private final Map<UUID, Resume> pending = new ConcurrentHashMap<>();
    /** tables waiting for the writer, newest snapshot wins */
    private final Map<UUID, Live> dirty = new ConcurrentHashMap<>();
    private final ExecutorService writer = Executors.newSingleThreadExecutor(r -> {
        Thread thread = new Thread(r, "solo-save-writer");
        thread.setDaemon(true);
        return thread;
    });
    private volatile long prunedAt;

    private SoloGames() {
        GameSnapshot.setLoader(PluginUtil.classLoader);
    }

    public static SoloGames get() {
        return INSTANCE;
    }

    // ---- the table hooks

    /**
     * A game is about to start at a table: when it's a solo table, its turns save themselves, and a resume waiting
     * for the table carries on from its save.
     */
    public void prepareGame(TableController controller, GameOptions gameOptions) {
        try {
            Table table = controller.getTable();
            Match match = controller.getMatch();
            if (table == null || match == null || table.isTournamentSubTable() || table.isTournament()) {
                return;
            }
            SavedTable info = describe(controller, table, match);
            if (info == null) {
                return;
            }
            UUID tableId = table.getId();
            Resume resume = pending.remove(tableId);
            Map<UUID, UUID> savedToNew = null;
            if (resume != null) {
                savedToNew = applyResume(resume, match, gameOptions, info);
            }
            Live entry = new Live(tableId, info);
            entry.gameId = match.getGame() == null ? null : match.getGame().getId();
            if (resume != null) {
                entry.whatIf = info.title != null && info.title.startsWith("What if");
                entry.resumedFromTurn = resume.fromTurn;
                // Seed latest immediately so "Try this turn again" / "Save and leave" work right after a fork or resume (#482)
                if (resume.line != null) {
                    entry.latestLine = resume.line;
                    entry.latestLineTurn = resume.fromTurn;
                } else if (gameOptions.resumeFrom != null) {
                    entry.latest = gameOptions.resumeFrom;
                }
            }
            live.put(tableId, entry);
            if (resume != null && entry.gameId != null) {
                seedResumedTurns(entry, resume, savedToNew, gameOptions.resumeFrom);
            }
            // End multiplayer solo tables as soon as the sole human leaves so branching or leaving never leaves zombie AI tables (#519)
            gameOptions.endWhenHumansAreOut = true;
            gameOptions.turnSnapshots = snapshot -> snapshotTaken(entry, snapshot);
        } catch (RuntimeException e) {
            // saving is a convenience: never stop a game over it
            logger.warn("Solo: the game at table " + controller.getTable().getId() + " won't save itself", e);
        }
    }

    /** a game at a table ended: its automatic save goes (a kept one stays) */
    public void gameEnded(UUID tableId, Game game) {
        Live entry = live.remove(tableId);
        if (entry == null) {
            return;
        }
        dirty.remove(tableId);
        if (!entry.kept) {
            writer.submit(() -> {
                try {
                    SoloStore.get().deleteGame(tableId.toString());
                } catch (SQLException | RuntimeException e) {
                    logger.warn("Solo: an ended game's save couldn't be removed", e);
                }
            });
        }
    }

    // ---- what players do with saves

    /** whether a table is a solo table running now */
    public boolean isSolo(UUID tableId) {
        return tableId != null && live.containsKey(tableId);
    }

    /**
     * Whether a running table is a "What if" branch still on the exact turn it started from (no new turns played yet).
     * Re-branching again from such a table shouldn't pile up duplicate kept saves (#519).
     */
    public boolean isUnchangedWhatIf(UUID tableId) {
        Live entry = tableId == null ? null : live.get(tableId);
        if (entry == null || !entry.whatIf || entry.resumedFromTurn <= 0) {
            return false;
        }
        int currentTurn = entry.latestLine != null
                ? entry.latestLineTurn
                : (entry.latest != null ? entry.latest.getTurnNum() : entry.resumedFromTurn);
        return currentTurn <= entry.resumedFromTurn;
    }

    public boolean isRunning(String saveId) {
        try {
            return live.containsKey(UUID.fromString(saveId));
        } catch (IllegalArgumentException e) {
            return false;
        }
    }

    /** checks whether {@link #keep(UUID, String)} would succeed without mutating state (#423) */
    public String canKeep(UUID tableId, String user) {
        Live entry = tableId == null ? null : live.get(tableId);
        if (entry == null || !entry.info.user.equals(user)) {
            return "This isn't one of your games against the computer.";
        }
        if (entry.info.career != null) {
            return "Career games save themselves, but can't be kept: a save is a free take-back.";
        }
        if (mage.server.ladder.RankedService.isRanked(tableId)) {
            return "Ranked games can't be saved: a save is a free take-back.";
        }
        if (entry.latest == null && entry.latestLine == null) {
            return "The game saves at the start of each turn; there's nothing to keep before the first turn.";
        }
        return null;
    }

    /**
     * "Save and leave": the table's latest save stays after the player leaves the game. Free play only.
     *
     * @return null when kept, else why not
     */
    public String keep(UUID tableId, String user) {
        String problem = canKeep(tableId, user);
        if (problem != null) {
            return problem;
        }
        Live entry = live.get(tableId);
        GameSnapshot snapshot = entry.latest;
        String line = entry.latestLine;
        entry.kept = true;
        dirty.remove(tableId);
        try {
            if (line != null) {
                write(entry, lineBytes(line), entry.latestLineTurn, KEPT);
            } else {
                write(entry, snapshot.toBytes(), snapshot.getTurnNum(), KEPT);
            }
        } catch (SQLException | IOException | RuntimeException e) {
            entry.kept = false;
            logger.warn("Solo: a save couldn't be kept", e);
            return "The game couldn't be saved: " + e.getMessage();
        }
        // the player leaves it now: the save lists as resumable at once, not once the table has closed
        live.remove(tableId);
        return null;
    }

    /**
     * What a fork of a running solo game starts from: the start of its current turn. Free play forks as often as the
     * player likes; a Career game once, outside puzzles and trials, and pays half for it.
     *
     * @throws IllegalArgumentException when the game can't be forked, with why
     */
    public Resume forkOf(UUID tableId, String user) {
        Live entry = tableId == null ? null : live.get(tableId);
        if (entry == null || !entry.info.user.equals(user)) {
            throw new IllegalArgumentException("This isn't one of your games against the computer.");
        }
        if (mage.server.ladder.RankedService.isRanked(tableId)) {
            throw new IllegalArgumentException("Ranked games are played without take-backs.");
        }
        CareerService.CareerTable career = entry.info.career;
        if (career != null) {
            // a Career game may take one turn back, and is marked for it (S011)
            if (!career.allowsAssists()) {
                throw new IllegalArgumentException("Puzzles and trials start again from their own retry, not from a turn.");
            }
            if (career.takeBacks >= CareerService.TAKE_BACKS_PER_GAME) {
                throw new IllegalArgumentException("You've already taken back a turn in this game.");
            }
        }
        GameSnapshot snapshot = entry.latest;
        String line = entry.latestLine;
        if (snapshot == null && line == null) {
            throw new IllegalArgumentException("There's no turn to go back to yet.");
        }
        if (career != null) {
            CareerService.get().assisted(tableId, entry.gameId, "take-back");
            // the old table stops playing for anything: the new one carries on for it
            CareerService.get().forget(tableId);
        }
        return line != null
                ? new Resume(entry.info, null, null, line, entry.gameId, entry.latestLineTurn)
                : new Resume(entry.info, snapshot, null, null, entry.gameId, snapshot.getTurnNum());
    }

    /** what the player of a running solo game may still ask for: hints and take-backs (S010, S011) */
    public SoloViews.Assists assists(UUID tableId, String user) {
        Live entry = tableId == null ? null : live.get(tableId);
        SoloViews.Assists assists = new SoloViews.Assists();
        if (entry == null || !entry.info.user.equals(user)) {
            assists.why = "This isn't one of your games against the computer.";
            return assists;
        }
        CareerService.CareerTable career = entry.info.career;
        if (career == null) {
            assists.hints = true;
            assists.takeBack = entry.latest != null || entry.latestLine != null;
            return assists;
        }
        assists.career = true;
        assists.assisted = career.assisted;
        if (!career.allowsAssists()) {
            assists.why = "Puzzles and trials are tests of their own: no hints or take-backs.";
            return assists;
        }
        assists.hintsLeft = Math.max(0, CareerService.HINTS_PER_GAME - career.hintsUsed);
        assists.hints = assists.hintsLeft > 0;
        assists.takeBacksLeft = Math.max(0, CareerService.TAKE_BACKS_PER_GAME - career.takeBacks);
        assists.takeBack = assists.takeBacksLeft > 0 && (entry.latest != null || entry.latestLine != null);
        return assists;
    }

    /** the table id a running game is at, for a player of it */
    public UUID tableOfGame(UUID gameId) {
        if (gameId == null) {
            return null;
        }
        for (Live entry : live.values()) {
            if (gameId.equals(entry.gameId)) {
                return entry.tableId;
            }
        }
        return null;
    }

    /**
     * A save to resume.
     *
     * @throws IllegalArgumentException when it can't be, with why
     */
    public Resume load(String saveId, String user) throws SQLException {
        if (isRunning(saveId)) {
            throw new IllegalArgumentException("That game is still running: rejoin it from your open games.");
        }
        byte[][] row = SoloStore.get().loadGame(saveId, user);
        if (row == null) {
            throw new IllegalArgumentException("That save is gone.");
        }
        try {
            SavedTable info = (SavedTable) readObject(row[0]);
            return resumeOf(info, row[1], saveId, info.sourceGameId, 0);
        } catch (IOException | ClassNotFoundException | ClassCastException e) {
            logger.warn("Solo: save " + saveId + " can't be read", e);
            throw new IllegalArgumentException("That save can't be read on this server version.");
        }
    }

    /** the turns a solo game can be played again from, for its player (S013, S014) */
    public List<SoloStore.TurnRow> turns(UUID gameId, String user) throws SQLException {
        flush();
        String owner = SoloStore.get().lineOwner(gameId.toString());
        if (owner == null || !owner.equals(user)) {
            return new ArrayList<>();
        }
        return SoloStore.get().turns(gameId.toString());
    }

    /**
     * A what-if line: a solo game, running or over, played again from the start of one of its turns at a new table.
     * It's always free play: a Career game's line pays nothing, and the game it came from is untouched.
     *
     * @throws IllegalArgumentException when there's no such turn, with why
     */
    public Resume whatIf(UUID gameId, int turn, String user) throws SQLException {
        flush();
        byte[][] row = SoloStore.get().loadTurn(gameId.toString(), turn, user);
        if (row == null) {
            throw new IllegalArgumentException("That turn of the game wasn't kept.");
        }
        try {
            SavedTable info = (SavedTable) readObject(row[0]);
            info.career = null;
            if (info.title == null || !info.title.startsWith("What if")) {
                info.title = "What if: " + (info.title == null ? "a game" : info.title);
            }
            if (info.options != null) {
                info.options.setName(info.title);
                // a what-if is free play: take-backs as usual
                info.options.setRollbackTurnsAllowed(true);
            }
            return resumeOf(info, row[1], null, gameId, turn);
        } catch (IOException | ClassNotFoundException | ClassCastException e) {
            logger.warn("Solo: turn " + turn + " of game " + gameId + " can't be read", e);
            throw new IllegalArgumentException("That turn can't be read on this server version.");
        }
    }

    /** whether a game is running at a solo table, a Career one */
    public boolean isCareerGame(UUID gameId) {
        for (Live entry : live.values()) {
            if (gameId.equals(entry.gameId)) {
                return entry.info.career != null;
            }
        }
        return false;
    }

    /** a new table about to start will carry on from {@code resume} */
    public void expectResume(UUID tableId, Resume resume) {
        pending.put(tableId, resume);
        if (resume.info.career != null) {
            CareerService.get().adopt(tableId, resume.info.career);
        }
    }

    /** a table set up for a resume was abandoned before it started */
    public void cancelResume(UUID tableId) {
        if (tableId != null) {
            pending.remove(tableId);
        }
    }

    public List<SoloStore.SavedRow> list(String user) throws SQLException {
        prune();
        return SoloStore.get().savedGames(user);
    }

    public boolean delete(String saveId, String user) throws SQLException {
        if (isRunning(saveId)) {
            throw new IllegalArgumentException("That game is still running.");
        }
        return SoloStore.get().deleteGame(saveId, user);
    }

    // ---- inside

    private static SavedTable describe(TableController controller, Table table, Match match) {
        MatchOptions options = controller.getOptions();
        if (options == null) {
            return null;
        }
        SavedTable info = new SavedTable();
        int humans = 0;
        int computers = 0;
        Seat[] seats = table.getSeats();
        for (Seat seat : seats) {
            if (seat.getPlayer() == null) {
                return null;
            }
            MatchPlayer matchPlayer = match.getPlayer(seat.getPlayer().getId());
            if (matchPlayer == null || matchPlayer.getDeck() == null) {
                return null;
            }
            SavedSeat saved = new SavedSeat();
            saved.name = seat.getPlayer().getName();
            saved.type = seat.getPlayerType();
            saved.human = seat.getPlayer().isHuman();
            Integer skill = controller.skillOf(seat.getPlayer().getId());
            saved.skill = skill == null ? 1 : skill;
            saved.deck = matchPlayer.getDeck().prepareCardsOnlyDeck();
            saved.wins = matchPlayer.getWins();
            saved.playerId = seat.getPlayer().getId();
            if (saved.human) {
                humans++;
                info.user = saved.name;
            } else {
                computers++;
            }
            info.seats.add(saved);
        }
        if (humans != 1 || computers < 1) {
            return null;
        }
        info.options = options;
        info.title = options.getName();
        info.career = CareerService.get().tableInfo(table.getId());
        return info;
    }

    static Map<UUID, UUID> mapSeats(List<SavedSeat> savedSeats, List<SavedSeat> newSeats) {
        Map<UUID, UUID> savedToNew = new HashMap<>();
        // Queue per name so multiplayer games with identically named AI seats still map 1-to-1 (#519)
        Map<String, java.util.Deque<UUID>> byName = new HashMap<>();
        for (SavedSeat seat : newSeats) {
            byName.computeIfAbsent(seat.name, k -> new java.util.ArrayDeque<>()).addLast(seat.playerId);
        }
        for (SavedSeat seat : savedSeats) {
            java.util.Deque<UUID> ids = byName.get(seat.name);
            UUID newId = ids == null ? null : ids.pollFirst();
            if (newId == null) {
                throw new IllegalStateException("The resumed table has no seat for " + seat.name);
            }
            savedToNew.put(seat.playerId, newId);
        }
        return savedToNew;
    }

    private static Map<UUID, UUID> applyResume(Resume resume, Match match, GameOptions gameOptions, SavedTable now) {
        Map<UUID, UUID> savedToNew = mapSeats(resume.info.seats, now.seats);
        for (SavedSeat seat : resume.info.seats) {
            UUID newId = savedToNew.get(seat.playerId);
            MatchPlayer matchPlayer = match.getPlayer(newId);
            // match wins from the games before this one
            if (matchPlayer != null) {
                for (int i = matchPlayer.getWins(); i < seat.wins; i++) {
                    matchPlayer.addWin();
                }
            }
        }
        if (resume.line != null) {
            // a hosted game's: the host plays its line again to the turn, and carries on (RustHost.host)
            gameOptions.hostedLine = resume.line;
        } else {
            gameOptions.resumeFrom = resume.snapshot.withPlayers(savedToNew);
            // the snapshot carries its own random state
            gameOptions.seed = null;
        }
        if (resume.saveId != null) {
            String saveId = resume.saveId;
            INSTANCE.writer.submit(() -> {
                try {
                    SoloStore.get().deleteGame(saveId);
                } catch (SQLException | RuntimeException e) {
                    logger.warn("Solo: a resumed save couldn't be removed", e);
                }
            });
        }
        return savedToNew;
    }

    /**
     * Copies turns strictly before {@code resume.fromTurn} from {@code resume.sourceGameId} and seeds the resumed turn
     * itself into {@code entry}'s new game line so forking, resuming, or playing an earlier turn keeps every turn
     * available immediately (#423, #482).
     */
    void seedResumedTurns(Live entry, Resume resume, Map<UUID, UUID> savedToNew, GameSnapshot resumedSnapshot) {
        UUID newGameId = entry.gameId;
        writer.submit(() -> {
            try {
                boolean hasLine = false;
                if (resume.sourceGameId != null && resume.fromTurn > 1 && savedToNew != null) {
                    List<SoloStore.TurnSnapshotRow> prior = SoloStore.get().loadTurnsBefore(resume.sourceGameId.toString(), resume.fromTurn);
                    if (!prior.isEmpty()) {
                        SoloStore.get().putLine(newGameId.toString(), entry.info.user, writeObject(entry.info));
                        entry.lined = true;
                        hasLine = true;
                        for (SoloStore.TurnSnapshotRow row : prior) {
                            if (row.snapshot == null) {
                                continue;
                            }
                            byte[] carried;
                            if (lineOf(row.snapshot) != null) {
                                carried = row.snapshot;
                            } else {
                                carried = GameSnapshot.fromBytes(row.snapshot).withPlayers(savedToNew).toBytes();
                            }
                            SoloStore.get().putTurn(newGameId.toString(), row.turn, row.active, carried);
                        }
                    }
                }
                if (resume.fromTurn > 0 && (resume.line != null || resumedSnapshot != null)) {
                    if (!hasLine) {
                        SoloStore.get().putLine(newGameId.toString(), entry.info.user, writeObject(entry.info));
                        entry.lined = true;
                    }
                    String active = resumedSnapshot != null ? seatName(entry.info, resumedSnapshot.getActivePlayerId()) : "";
                    byte[] payload = resume.line != null ? lineBytes(resume.line) : resumedSnapshot.toBytes();
                    SoloStore.get().putTurn(newGameId.toString(), resume.fromTurn, active, payload);
                }
            } catch (SQLException | IOException | RuntimeException e) {
                logger.warn("Solo: earlier turns from game " + resume.sourceGameId + " couldn't be carried over", e);
            }
        });
    }

    /**
     * A Rust-hosted game at a solo table is at a turn's start (RustHost.turn): its line, kept as a Java game's turn
     * snapshot is (the latest for "save and leave" and "try this turn again", every turn for what-ifs).
     */
    public void hostedTurn(UUID tableId, UUID gameId, int turn, UUID activePlayerId, String line) {
        Live entry = tableId == null ? null : live.get(tableId);
        if (entry == null || entry.kept) {
            return;
        }
        if (gameId != null && !gameId.equals(entry.gameId)) {
            entry.gameId = gameId;
        }
        turnTaken(entry, turn, activePlayerId, () -> lineBytes(line), () -> {
            entry.latestLine = line;
            entry.latestLineTurn = turn;
            entry.latest = null;
        });
    }

    private void snapshotTaken(Live entry, GameSnapshot snapshot) {
        if (entry.kept) {
            return;
        }
        turnTaken(entry, snapshot.getTurnNum(), snapshot.getActivePlayerId(), snapshot::toBytes, () -> entry.latest = snapshot);
    }

    /** a saved turn's bytes, made on the writer's thread */
    private interface TurnBytes {
        byte[] get() throws IOException;
    }

    /** a turn's save (a snapshot or a hosted game's line): every turn for what-ifs, the latest as the save */
    private void turnTaken(Live entry, int turn, UUID activePlayerId, TurnBytes bytes, Runnable latest) {
        UUID gameId = entry.gameId;
        if (gameId != null) {
            // every turn is kept for what-if lines; the save below keeps only the latest
            writer.submit(() -> {
                try {
                    String id = gameId.toString();
                    if (!entry.lined || SoloStore.get().lineOwner(id) == null) {
                        SoloStore.get().putLine(id, entry.info.user, writeObject(entry.info));
                        entry.lined = true;
                    }
                    SoloStore.get().putTurn(id, turn, seatName(entry.info, activePlayerId), bytes.get());
                } catch (SQLException | IOException | RuntimeException e) {
                    logger.warn("Solo: a turn couldn't be kept for what-ifs", e);
                }
            });
        }
        latest.run();
        if (dirty.put(entry.tableId, entry) == null) {
            writer.submit(() -> {
                Live next = dirty.remove(entry.tableId);
                if (next == null || next.kept || !live.containsKey(entry.tableId)) {
                    return;
                }
                try {
                    String line = next.latestLine;
                    GameSnapshot snapshot = next.latest;
                    if (line != null) {
                        write(next, lineBytes(line), next.latestLineTurn, AUTO);
                    } else if (snapshot != null) {
                        write(next, snapshot.toBytes(), snapshot.getTurnNum(), AUTO);
                    }
                } catch (SQLException | IOException | RuntimeException e) {
                    logger.warn("Solo: a turn couldn't be saved", e);
                }
            });
        }
    }

    private static String seatName(SavedTable info, UUID playerId) {
        for (SavedSeat seat : info.seats) {
            if (seat.playerId != null && seat.playerId.equals(playerId)) {
                return seat.name;
            }
        }
        return "";
    }

    private void write(Live entry, byte[] bytes, int turn, String kind) throws SQLException, IOException {
        SavedTable info = entry.info;
        info.sourceGameId = entry.gameId;
        StringBuilder opponents = new StringBuilder();
        for (SavedSeat seat : info.seats) {
            if (!seat.human) {
                if (opponents.length() > 0) {
                    opponents.append(", ");
                }
                opponents.append(seat.name);
            }
        }
        SoloStore.get().saveGame(entry.tableId.toString(), info.user, kind, info.career != null, turn,
                info.title == null ? "" : info.title, opponents.toString(),
                info.options.getGameType() == null ? "" : info.options.getGameType(),
                writeObject(info), bytes);
    }

    private void prune() {
        if (System.currentTimeMillis() - prunedAt >= PRUNE_EVERY_MS) {
            prune(true);
        }
    }

    /**
     * Drops saves and what-if lines past their keep.
     *
     * @return the saves and lines removed, or -1 when it failed (it is tried again next time)
     */
    public int prune(boolean log) {
        long now = System.currentTimeMillis();
        prunedAt = now;
        try {
            int games = SoloStore.get().pruneGames(now - RETENTION_MS, SAVES_PER_USER);
            List<String> activeLines = new ArrayList<>();
            for (Live entry : live.values()) {
                if (entry.gameId != null) {
                    activeLines.add(entry.gameId.toString());
                }
            }
            int lines = SoloStore.get().pruneLines(now - LINE_RETENTION_MS, LINES_PER_USER, activeLines);
            if (log && games + lines > 0) {
                logger.info("Solo: removed " + games + " old saved games and " + lines + " what-if lines");
            }
            return games + lines;
        } catch (SQLException | RuntimeException e) {
            prunedAt = 0;
            logger.warn("Solo: old saves couldn't be removed", e);
            return -1;
        }
    }

    /** waits for queued writes (tests, shutdown) */
    public void flush() {
        try {
            writer.submit(() -> null).get(10, TimeUnit.SECONDS);
        } catch (Exception e) {
            logger.warn("Solo: waiting for saves failed", e);
        }
    }

    static byte[] writeObject(Object value) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(value);
        }
        return bytes.toByteArray();
    }

    static Object readObject(byte[] data) throws IOException, ClassNotFoundException {
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(data)) {
            @Override
            protected Class<?> resolveClass(ObjectStreamClass desc) throws IOException, ClassNotFoundException {
                try {
                    return Class.forName(desc.getName(), false, PluginUtil.classLoader);
                } catch (ClassNotFoundException e) {
                    return super.resolveClass(desc);
                }
            }
        }) {
            return in.readObject();
        }
    }
}
