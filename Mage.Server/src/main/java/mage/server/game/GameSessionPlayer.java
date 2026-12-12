package mage.server.game;

import mage.choices.Choice;
import mage.constants.ManaType;
import mage.constants.PlayerAction;
import mage.constants.Zone;
import mage.game.Game;
import mage.game.Table;
import mage.interfaces.callback.ClientCallback;
import mage.interfaces.callback.ClientCallbackMethod;
import mage.players.PlayableObjectsList;
import mage.players.Player;
import mage.server.User;
import mage.server.managers.ManagerFactory;
import mage.server.managers.UserManager;
import mage.util.MultiAmountMessage;
import mage.util.ThreadUtils;
import mage.view.*;
import org.apache.log4j.Logger;

import java.io.Serializable;
import java.util.*;
import java.util.concurrent.ExecutorService;

/**
 * @author BetaSteward_at_googlemail.com
 */
public class GameSessionPlayer extends GameSessionWatcher {

    private static final Logger logger = Logger.getLogger(GameSessionPlayer.class);

    private final UserManager userManager;
    private final PlayableCache playableCache = new PlayableCache();
    private final UUID playerId;

    private final ExecutorService callExecutor;

    public GameSessionPlayer(ManagerFactory managerFactory, Game game, UUID userId, UUID playerId) {
        super(managerFactory.userManager(), userId, game, true);
        this.userManager = managerFactory.userManager();
        this.callExecutor = managerFactory.threadExecutor().getCallExecutor();
        this.playerId = playerId;
    }

    static public GameView generateDefaultGameViewForPlayer(Game game, UUID playerId) {
        return new GameView(game.getState(), game, playerId, null);
    }

    public UUID getPlayerId() {
        return this.playerId;
    }

    @Override
    public void cleanUp() {
        super.cleanUp();
    }

    public void ask(final String question, final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_ASK, game.getId(), new GameClientMessage(getGameView(), options, question)))
            );
        }
    }

    public void target(final String question, final CardsView cardView, final Set<UUID> targets, final boolean required, final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user -> {
                user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_TARGET, game.getId(), new GameClientMessage(getGameView(), options, question, cardView, targets, required)));
            });

        }
    }

    public void select(final String message, final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_SELECT, game.getId(), new GameClientMessage(getGameView(), options, message))));
        }
    }

    public void chooseAbility(final AbilityPickerView abilities) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_CHOOSE_ABILITY, game.getId(), abilities)));
        }

    }

    public void choosePile(final String message, final CardsView pile1, final CardsView pile2) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_CHOOSE_PILE, game.getId(), new GameClientMessage(getGameView(), null, message, pile1, pile2))));
        }

    }

    public void chooseChoice(final Choice choice) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_CHOOSE_CHOICE, game.getId(), new GameClientMessage(getGameView(), null, choice))));
        }

    }

    public void playMana(final String message, final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_PLAY_MANA, game.getId(), new GameClientMessage(getGameView(), options, message))));
        }
    }

    public void playXMana(final String message) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_PLAY_XMANA, game.getId(), new GameClientMessage(getGameView(), null, message))));

        }
    }

    public void getAmount(final String message, final int min, final int max, final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user -> {
                user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_GET_AMOUNT, game.getId(), new GameClientMessage(getGameView(), options, message, min, max)));
            });
        }
    }

    public void getMultiAmount(final List<MultiAmountMessage> messages, final int min, final int max,
            final Map<String, Serializable> options) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user
                    -> user.fireCallback(new ClientCallback(ClientCallbackMethod.GAME_GET_MULTI_AMOUNT, game.getId(), new GameClientMessage(getGameView(), options, messages, min, max))));
        }
    }

    public void endGameInfo(Table table) {
        if (!killed) {
            userManager.getUser(userId).ifPresent(user -> user.fireCallback(new ClientCallback(ClientCallbackMethod.END_GAME_INFO, game.getId(), getGameEndView(playerId, table))));

        }
    }

    public void requestPermissionToRollbackTurn(UUID requestingUserId, int numberTurns) {
        if (!killed) {
            Optional<User> requestingUser = userManager.getUser(requestingUserId);
            Optional<User> requestedUser = userManager.getUser(userId);
            if (requestedUser.isPresent() && requestingUser.isPresent()) {
                String message;
                switch (numberTurns) {
                    case 0:
                        message = "Allow rollback to the start of the current turn?";
                        break;
                    case 1:
                        message = "Allow rollback to the start of the previous turn?";
                        break;
                    default:
                        message = "Allow to rollback " + numberTurns + " turns?";
                }
                UserRequestMessage userRequestMessage = new UserRequestMessage(
                        "Request by " + requestedUser.get().getName(), message);
                userRequestMessage.setRelatedUser(requestingUserId, requestingUser.get().getName());
                userRequestMessage.setGameId(game.getId());
                userRequestMessage.setButton1("Accept", PlayerAction.ADD_PERMISSION_TO_ROLLBACK_TURN);
                userRequestMessage.setButton2("Deny", PlayerAction.DENY_PERMISSION_TO_ROLLBACK_TURN);
                requestedUser.get().fireCallback(new ClientCallback(ClientCallbackMethod.USER_REQUEST_DIALOG, game.getId(), userRequestMessage));
            }
        }
    }

    public void requestPermissionToSeeHandCards(UUID watcherId) {
        if (!killed) {
            Optional<User> watcher = userManager.getUser(watcherId);
            Optional<User> user = userManager.getUser(userId);
            if (user.isPresent() && watcher.isPresent()) {
                UserRequestMessage userRequestMessage = new UserRequestMessage(
                        "User request",
                        "Allow user <b>" + watcher.get().getName() + "</b> for this match to see your hand cards?<br>"
                                + "(You can revoke this every time using related popup menu item of your battlefield.)");
                userRequestMessage.setRelatedUser(watcherId, watcher.get().getName());
                userRequestMessage.setGameId(game.getId());
                userRequestMessage.setButton1("Accept", PlayerAction.ADD_PERMISSION_TO_SEE_HAND_CARDS);
                userRequestMessage.setButton2("Reject", null);
                user.get().fireCallback(new ClientCallback(ClientCallbackMethod.USER_REQUEST_DIALOG, game.getId(), userRequestMessage));
            }
        }
    }

    public void sendPlayerUUID(UUID data) {
        game.getPlayer(playerId).setResponseUUID(data);
    }

    public void sendPlayerString(String data) {
        game.getPlayer(playerId).setResponseString(data);
    }

    public void sendPlayerManaType(UUID manaTypePlayerId, ManaType manaType) {
        game.getPlayer(playerId).setResponseManaType(manaTypePlayerId, manaType);
    }

    public void sendPlayerBoolean(Boolean data) {
        game.getPlayer(playerId).setResponseBoolean(data);
    }

    public void sendPlayerInteger(Integer data) {
        game.getPlayer(playerId).setResponseInteger(data);
    }

    @Override
    public GameView getGameView() {
        // game view calculation can take some time and can be called from non-game thread,
        // so recalculate game view by game thread only to protect from ConcurrentModificationException
        // warning, don't forget to sync logci with GameSessionWatcher and GameSessionPlayer
        if (this.lastGameView != null && !ThreadUtils.isRunGameThread()) {
            return this.lastGameView;
        }

        // full processing for player
        GameView gameView = prepareGameView(game, playerId, userId, playableCache);
        attachEvents(gameView, playerId);

        if (GameView.ENABLE_GAME_VIEW_CACHE) {
            this.lastGameView = gameView;
        }

        return gameView;
    }

    /**
     * Prepare client-server data. Can be used in real games or in unit tests
     *
     * @param game
     * @param playerId
     * @param userId   can be null for tests
     * @return
     */
    public static GameView prepareGameView(Game game, UUID playerId, UUID userId) {
        return prepareGameView(game, playerId, userId, null);
    }

    /**
     * The last playable highlights a player was sent, and the game they were worked out for: a priority stop sends the
     * player its view twice (the update, then the question), and working out what is playable copies the game twice
     * each time
     */
    public static final class PlayableCache {
        private String key;
        private PlayableObjectsList playable;
    }

    /**
     * @param cache the player's last playable highlights (null: worked out every time)
     */
    public static GameView prepareGameView(Game game, UUID playerId, UUID userId, PlayableCache cache) {
        // game copy do not help with ConcurrentModificationException so ignore it
        Game sourceGame = game;
        GameView gameView = new GameView(sourceGame.getState(), sourceGame, playerId, null);

        // playable info (if opponent under control then show opponent's playable)
        Player player = sourceGame.getPlayer(playerId); // null for watcher
        Player priorityPlayer = sourceGame.getPlayer(sourceGame.getPriorityPlayerId());
        Player controllingPlayer = priorityPlayer == null ? null : sourceGame.getPlayer(priorityPlayer.getTurnControlledBy());
        // a player asked to pay mana without holding priority (an attack tax like Propaganda's during declare
        // attackers, a cost an effect asks for) needs their own sources listed: the priority player's say nothing
        if (player != null && player != priorityPlayer && player.isInPayManaMode()
                && player.getId().equals(player.getTurnControlledBy())) {
            priorityPlayer = player;
            controllingPlayer = player;
        }
        if (controllingPlayer != null && player == controllingPlayer) {
            // paying mana is part of the key: the same game asks for attackers (nothing playable while they're
            // declared) and then, unchanged, for an attack tax's mana, when the player's mana sources are playable
            String key = cache == null ? null : GameChangeKey.of(sourceGame) + '|' + priorityPlayer.getId()
                    + '|' + priorityPlayer.isInPayManaMode();
            if (key != null && key.equals(cache.key)) {
                gameView.setCanPlayObjects(cache.playable);
            } else {
                // working it out copies and simulates the game: that mustn't draw from the game's own generator,
                // or what a client is shown would change the game's random results (and the Rust engine's copy)
                java.util.Random before = mage.util.RandomUtil.install(new java.util.Random(0));
                PlayableObjectsList playable;
                try {
                    playable = priorityPlayer.getPlayableObjects(sourceGame, Zone.ALL);
                } finally {
                    mage.util.RandomUtil.install(before);
                }
                gameView.setCanPlayObjects(playable);
                if (cache != null) {
                    cache.key = key;
                    cache.playable = playable;
                }
            }
        }

        processControlledPlayers(sourceGame, player, gameView);
        processWatchedHands(sourceGame, userId, gameView);
        //TODO: should player who controls another player's turn be able to look at all these cards?

        return gameView;
    }

    private static void processControlledPlayers(Game game, Player player, GameView gameView) {
        if (player == null) {
            // ignore watcher
            return;
        }
        gameView.getOpponentHands().clear();
        if (!player.getPlayersUnderYourControl().isEmpty()) {
            for (UUID controlledPlayerId : player.getPlayersUnderYourControl()) {
                Player opponent = game.getPlayer(controlledPlayerId);
                // whole card views, as the player's own hand: the controller casts from this hand (names, costs and
                // rules), not only looks at its pictures
                SimpleCardsView hand = new SimpleCardsView();
                new CardsView(game, opponent.getHand().getCards(game), controlledPlayerId).forEach(hand::put);
                gameView.getOpponentHands().put(opponent.getName(), hand);
            }
        }
    }

    public void removeGame() {
        userManager.getUser(userId).ifPresent(user -> user.removeGame(playerId));

    }

    public UUID getGameId() {
        return game.getId();
    }

    public void quitGame() {
        if (game != null) {
            final Player player = game.getPlayer(playerId);
            if (player != null && player.isInGame()) {
                callExecutor.execute(
                        () -> {
                            try {
                                if (game.getStartTime() == null) {
                                    // gameController is still waiting to start the game
                                    player.leave();
                                } else {
                                    // game was already started
                                    player.quit(game);
                                }

                            } catch (Exception ex) {
                                if (ex != null) {
                                    // It seems this can happen if two threads try to end the game at the exact same time (one wins and one ends here)
                                    logger.fatal("Game session game quit exception " + (ex.getMessage() == null ? "null" : ex.getMessage()));
                                    logger.debug("- gameId:" + game.getId() + "  playerId: " + playerId);
                                    if (ex.getCause() != null) {
                                        logger.debug("- Cause: " + (ex.getCause().getMessage() == null ? "null" : ex.getCause().getMessage()), ex);
                                    } else {
                                        logger.debug("- ex: " + ex, ex);
                                    }
                                } else {
                                    logger.fatal("Game session game quit exception - null  gameId:" + game.getId() + "  playerId: " + playerId);
                                }
                            }
                        }
                );

            }
        } else {
            logger.error("game object missing   playerId: " + (playerId == null ? "[null]" : playerId));
        }
    }

}
