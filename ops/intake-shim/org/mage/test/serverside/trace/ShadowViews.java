package org.mage.test.serverside.trace;

import com.google.gson.JsonElement;
import mage.game.Game;
import mage.game.events.PlayerQueryEvent;
import mage.game.trace.DecisionLog;
import mage.game.trace.StateFingerprint;
import mage.view.GameView;

import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;

/**
 * Self-contained shadow view recorder for detached upstream intake shims.
 * Uses {@link ShimJson} instead of Playmat's {@code Mage.Server} bridge classes so it compiles
 * cleanly inside a vanilla upstream {@code magefree/mage} checkout.
 */
final class ShadowViews {

    private final int every;
    private final List<Map<String, Object>> views = new ArrayList<>();
    private final List<Map<String, Object>> prompts = new ArrayList<>();
    private final List<Map<String, Object>> log = new ArrayList<>();

    ShadowViews(int every) {
        this.every = every;
    }

    void ask(Game game, PlayerQueryEvent event, int decision) {
        if (every <= 0 || event.getPlayerId() == null) {
            return;
        }
        if (decision % every != 0) {
            return;
        }
        GameView view = new GameView(game.getState(), game, event.getPlayerId(), null);
        Map<UUID, String> refs = DecisionLog.refs(game);
        Map<UUID, String> named = new HashMap<>(refs);
        int i = 0;
        for (mage.game.stack.StackObject object : game.getState().getStack()) {
            if (object instanceof mage.game.stack.Spell) {
                named.putIfAbsent(((mage.game.stack.Spell) object).getCard().getId(), "S" + i);
            }
            i++;
        }
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("decision", decision);
        m.put("seat", StateFingerprint.seats(game).indexOf(event.getPlayerId()));
        m.put("query", String.valueOf(event.getQueryType()));
        m.put("view", ShimJson.mapIds(ShimJson.GSON.toJsonTree(view), refs, named));
        views.add(m);
    }

    List<Map<String, Object>> getViews() {
        return views;
    }

    void log(Game game, String line, int decision) {
        if (every <= 0 || line == null) {
            return;
        }
        Map<String, Object> m = new LinkedHashMap<>();
        m.put("decision", decision);
        m.put("line", line);
        log.add(m);
    }

    List<Map<String, Object>> getPrompts() {
        return prompts;
    }

    List<Map<String, Object>> getLog() {
        return log;
    }

    static JsonElement mapIds(JsonElement e, Map<UUID, String> refs) {
        return ShimJson.mapIds(e, refs, refs);
    }
}
