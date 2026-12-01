package mage.game;

import mage.cards.decks.DeckCardInfo;
import mage.constants.PhaseStep;
import mage.util.Copyable;

import java.io.Serializable;
import java.util.Collection;
import java.util.Collections;
import java.util.HashSet;
import java.util.Set;
import java.util.function.Consumer;

/**
 * Game options for Mage game. Mainly used in tests to configure
 * {@link GameImpl} with specific params.
 *
 * @author ayratn
 */
public class GameOptions implements Serializable, Copyable<GameOptions> {

    private static final GameOptions deinstance = new GameOptions();

    public static GameOptions getDefault() {
        return deinstance;
    }

    /**
     * Defines the running mode. There are some exclusions made for test mode.
     */
    public boolean testMode = false;

    /**
     * Defines the turn number game should stop on. By default, is null meaning
     * that game shouldn't stop on any specific turn.
     */
    public Integer stopOnTurn = null;

    /**
     * Stop at the end of the turn if true otherwise stop at the beginning
     */
    public PhaseStep stopAtStep = PhaseStep.UNTAP;

    /**
     * If true, library won't be shuffled at the beginning of the game
     */
    public boolean skipInitShuffling = false;

    /**
     * If true, players can rollback turn if all players agree
     */
    public boolean rollbackTurnsAllowed = true;

    /**
     * Names of users banned from participating in the game
     */
    public Set<String> bannedUsers = new HashSet<>();

    /**
     * Cards to be given to each player as emblems
     */
    public Collection<DeckCardInfo> perPlayerEmblemCards = new HashSet<>();
    /**
     * Cards to be given to the starting player as emblems
     */
    public Collection<DeckCardInfo> globalEmblemCards = new HashSet<>();


    /**
     * Changes the starting state once before the first turn (see {@link GameSetup}); null for a normal game
     */
    public GameSetup setup = null;

    /**
     * Seed for the game's own random numbers (shuffles, mulligans, coin flips, the starting toss); null for a fresh
     * one. Two games with the same decks, seed and decisions draw the same cards.
     */
    public Long seed = null;

    /**
     * Start from a saved position instead of from opening hands (a resumed or forked game, see {@link GameSnapshot});
     * null for a normal game
     */
    public GameSnapshot resumeFrom = null;

    /**
     * A game the Rust host played, carried on from the start of one of its turns (a resumed or forked game): its line
     * as the host wrote it (JSON, docs/rust/GameHost.md "Saves"); the host plays it, Java never does. Null for none.
     */
    public String hostedLine = null;

    /**
     * End a multiplayer game as soon as no human players remain in the game, instead of letting AI players finish it
     * out (solo multiplayer games, #519).
     */
    public boolean endWhenHumansAreOut = false;

    /**
     * Receives the game as it stands at the start of every turn (on the game thread), to save it or fork it later;
     * null for none. Not part of a saved game.
     */
    public transient Consumer<GameSnapshot> turnSnapshots = null;

    /**
     * Records state fingerprints as the game goes (see {@link mage.game.trace.GameTrace}); null for none. Not part of a
     * saved game.
     */
    public transient mage.game.trace.GameTrace trace = null;

    /**
     * Keeps every human player's answer, or gives recorded answers back instead of waiting for them (see
     * {@link mage.game.trace.DecisionLog}); null for neither. Not part of a saved game.
     */
    public transient mage.game.trace.DecisionLog decisions = null;

    // PLANECHASE game mode
    public boolean planeChase = false;
    // xmage uses increased by 1/3 chances (2/2/9) for chaos/planar result, see 1a9f12f5767ce0beeed26a8ff5c8a8f9490c9c47
    // if you need combo support with 6-sides rolls then it can be reset to original values
    public static final int PLANECHASE_PLANAR_DIE_CHAOS_SIDES = 2; // original: 1
    public static final int PLANECHASE_PLANAR_DIE_PLANAR_SIDES = 2; // original: 1
    public static final int PLANECHASE_PLANAR_DIE_TOTAL_SIDES = 9; // original: 6

    public GameOptions() {
        super();
    }

    private GameOptions(final GameOptions options) {
        this.testMode = options.testMode;
        this.stopOnTurn = options.stopOnTurn;
        this.stopAtStep = options.stopAtStep;
        this.skipInitShuffling = options.skipInitShuffling;
        this.rollbackTurnsAllowed = options.rollbackTurnsAllowed;
        this.bannedUsers.addAll(options.bannedUsers);
        this.planeChase = options.planeChase;
        this.perPlayerEmblemCards = new HashSet<>(options.perPlayerEmblemCards);
        this.globalEmblemCards = new HashSet<>(options.globalEmblemCards);
        this.setup = options.setup;
        this.seed = options.seed;
        this.resumeFrom = options.resumeFrom;
        this.hostedLine = options.hostedLine;
        this.endWhenHumansAreOut = options.endWhenHumansAreOut;
        this.turnSnapshots = options.turnSnapshots;
        this.trace = options.trace;
        this.decisions = options.decisions;
    }

    @Override
    public GameOptions copy() {
        return new GameOptions(this);
    }
}
