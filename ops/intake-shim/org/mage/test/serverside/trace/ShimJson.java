package org.mage.test.serverside.trace;

import com.google.gson.Gson;
import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonDeserializer;
import com.google.gson.JsonElement;
import com.google.gson.JsonNull;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import com.google.gson.JsonSerializer;
import mage.cards.repository.CardInfo;
import mage.cards.repository.CardRepository;
import mage.view.CardView;
import mage.view.SimpleCardView;

import java.util.Date;
import java.util.HashMap;
import java.util.Map;
import java.util.UUID;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Self-contained JSON codec and UUID reference mapper for detached upstream intake shims.
 * Replaces {@code mage.server.websocket.rpc.JsonCodec} and {@code mage.server.game.RustViews.mapIds}
 * so {@link CardFactsTest} and {@link ShadowViews} compile against vanilla upstream {@code magefree/mage}
 * without depending on Playmat's {@code Mage.Server} classes.
 */
final class ShimJson {

    private static final Pattern UUID_TEXT = Pattern.compile(
            "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}");
    private static final Pattern SHORT_ID = Pattern.compile("\\[([0-9a-f]{3})]");

    static final Gson GSON = new GsonBuilder()
            .registerTypeAdapter(UUID.class, (JsonSerializer<UUID>) (src, type, context) ->
                    src == null ? JsonNull.INSTANCE : new JsonPrimitive(src.toString()))
            .registerTypeAdapter(UUID.class, (JsonDeserializer<UUID>) (json, type, context) ->
                    json == null || json.isJsonNull() ? null : UUID.fromString(json.getAsString()))
            .registerTypeHierarchyAdapter(Date.class, (JsonSerializer<Date>) (src, type, context) ->
                    src == null ? JsonNull.INSTANCE : new JsonPrimitive(src.getTime()))
            .registerTypeHierarchyAdapter(Date.class, (JsonDeserializer<Date>) (json, type, context) ->
                    json == null || json.isJsonNull() ? null : new Date(json.getAsLong()))
            .registerTypeAdapter(SimpleCardView.class, (JsonSerializer<SimpleCardView>) (src, type, context) ->
                    src instanceof CardView ? context.serialize(src, CardView.class) : serializeSimpleCard(src))
            .create();

    private ShimJson() {
    }

    private static JsonElement serializeSimpleCard(SimpleCardView src) {
        JsonObject json = new JsonObject();
        json.addProperty("id", src.getId() == null ? null : src.getId().toString());
        json.addProperty("expansionSetCode", src.getExpansionSetCode());
        json.addProperty("setCode", src.getExpansionSetCode());
        json.addProperty("cardNumber", src.getCardNumber());
        json.addProperty("usesVariousArt", src.getUsesVariousArt());
        json.addProperty("gameObject", src.isGameObject());
        json.addProperty("isChoosable", src.isChoosable());
        json.addProperty("isSelected", src.isSelected());

        String setCode = src.getExpansionSetCode();
        String cardNumber = src.getCardNumber();
        if (setCode != null && cardNumber != null) {
            CardInfo info = CardRepository.instance.findCard(setCode, cardNumber);
            if (info != null && info.getName() != null) {
                json.addProperty("name", info.getName());
                json.addProperty("displayName", info.getName());
            }
        }
        return json;
    }

    static JsonElement mapIds(JsonElement e, Map<UUID, String> refs) {
        return mapIds(e, refs, refs);
    }

    static JsonElement mapIds(JsonElement e, Map<UUID, String> refs, Map<UUID, String> named) {
        Map<String, String> shorts = new HashMap<>();
        Map<String, Integer> ranks = new HashMap<>();
        for (Map.Entry<UUID, String> r : named.entrySet()) {
            String k = r.getKey().toString().substring(0, 3);
            String ref = r.getValue();
            int rank = ref.matches("[PHGBSEC][0-9]+(\\.[0-9]+)?") ? 2 : ref.matches("L[0-9]+\\.[0-9]+") ? 1 : 0;
            int was = ranks.getOrDefault(k, -1);
            if (rank > was) {
                ranks.put(k, rank);
                shorts.put(k, ref);
            } else if (rank == was && !ref.equals(shorts.get(k))) {
                shorts.put(k, "");
            }
        }
        return mapTree(e, refs, shorts);
    }

    private static JsonElement mapTree(JsonElement e, Map<UUID, String> refs, Map<String, String> shorts) {
        if (e == null || e.isJsonNull()) {
            return e;
        }
        if (e.isJsonPrimitive()) {
            JsonPrimitive p = e.getAsJsonPrimitive();
            return p.isString() ? new JsonPrimitive(mapShort(mapText(p.getAsString(), refs), shorts)) : p;
        }
        if (e.isJsonArray()) {
            JsonArray out = new JsonArray();
            for (JsonElement x : e.getAsJsonArray()) {
                out.add(mapTree(x, refs, shorts));
            }
            return out;
        }
        JsonObject out = new JsonObject();
        for (Map.Entry<String, JsonElement> x : e.getAsJsonObject().entrySet()) {
            out.add(mapText(x.getKey(), refs), mapTree(x.getValue(), refs, shorts));
        }
        return out;
    }

    private static String mapShort(String s, Map<String, String> shorts) {
        if (s.indexOf('[') < 0) {
            return s;
        }
        Matcher m = SHORT_ID.matcher(s);
        StringBuffer out = new StringBuffer();
        while (m.find()) {
            String ref = shorts.get(m.group(1));
            m.appendReplacement(out, Matcher.quoteReplacement(ref == null || ref.isEmpty() ? m.group() : "[" + ref + "]"));
        }
        m.appendTail(out);
        return out.toString();
    }

    private static String mapText(String s, Map<UUID, String> refs) {
        if (s.length() < 36 || !s.contains("-")) {
            return s;
        }
        Matcher m = UUID_TEXT.matcher(s);
        StringBuffer out = new StringBuffer();
        while (m.find()) {
            String ref = refs.get(UUID.fromString(m.group()));
            m.appendReplacement(out, Matcher.quoteReplacement(ref == null ? "?" : ref));
        }
        m.appendTail(out);
        return out.toString();
    }
}
