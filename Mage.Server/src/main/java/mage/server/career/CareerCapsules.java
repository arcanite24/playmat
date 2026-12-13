package mage.server.career;

import com.google.gson.Gson;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.google.gson.reflect.TypeToken;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.io.Reader;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.sql.SQLException;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.Set;

/**
 * Capsule machines (M29): Career's gachapon. A machine holds ten themed sets of five cosmetics; a token buys a pull,
 * and a pull gives one item the player doesn't have yet, picked at random, so every pull is new and a machine is
 * finished in exactly as many pulls as it holds. Finishing a set gives its sleeve, finishing a machine its own reward
 * and title. Machines come in waves, as content (resources/career/machines/index.json and one file per machine;
 * site/docs/capsules.html says how to add one). Machine 1 holds full-art card styles (kind "cardstyle"): worn on a
 * card, a style replaces the printed card's look with a painting, everywhere that card is drawn.
 */
public final class CareerCapsules {

    /** the cosmetic kind of a card style */
    public static final String CARD_STYLE = "cardstyle";
    /** pulls one request may ask for */
    public static final int MAX_PULLS = 10;
    /** the token bundles the shop sells */
    public static final List<Integer> BUNDLES = Collections.unmodifiableList(java.util.Arrays.asList(1, 5, 10));

    /** A machine's colours: its cabinet's body and trim. */
    public static class CareerCabinet {
        public String body;
        public String trim;
    }

    /** One capsule: a card style of one card, or a typed cosmetic inside a "mixed" machine. */
    public static class CareerMachineItem {
        /** "<set>-<slug>"; cardstyles live at cardstyle/<set>/<slug>.webp, mixed items at <kind>/<id>.webp */
        public String id;
        /** optional per-item cosmetic kind for "mixed" machines (playmat, avatar, pet, frame, cmdframe, sleeve, ...) */
        public String kind;
        /** display name for non-cardstyle items */
        public String name;
        public String es;
        /** the card it styles, by its English name (cardstyle items only) */
        public String card;
        /** what the picture shows (the art prompt) */
        public String subject;
        /** optional explicit rarity (common, uncommon, rare, mythic); null defaults to rare in the catalog */
        public String rarity;
        /** optional layout treatment (full-art, m15, extended, borderless, retro, showcase, popout, diorama) */
        public String treatment;
        /** optional CardConjurer frame preset id */
        public String frameVariant;
        /** optional surface finish (matte, foil, etched, gilded, surge, galaxy, neon, lenticular); null defaults to matte */
        public String finish;
        /** optional offline SAM 3 prompt for semantic foil / emissive masking */
        public String foilPrompt;
        /** optional offline SAM 3 / Nano Banana 3 prompt for pop-out foreground cutout */
        public String fgPrompt;
        /** optional layer manifest flags for multi-layer and shader-driven treatments */
        public CareerCosmetics.CardStyleLayers layers;
        /** optional look metadata for mixed items */
        public String color;
        public String dye;
        public List<String> shades;
        public String light;
        public String dark;
        public String ring;
        public String accent;
        public String style;
    }

    /** Five capsules in one style and theme. */
    public static class CareerMachineSet {
        public String id;
        public String name;
        public String es;
        /** the capsule's colour (#rrggbb) */
        public String capsule;
        /** the set's art style (the art prompt) */
        public String style;
        public List<CareerMachineItem> items = new ArrayList<>();
        /** what finishing the set gives: its sleeve */
        public CareerProgress.CareerCosmetic reward;
    }

    /** A machine, as content and as the shop shows it. */
    public static class CareerMachine {
        public String id;
        /** the wave it came in; the shop shows the newest first */
        public int wave;
        /** true when the machine has moved into the Legacy Archive vault (still pullable) */
        public Boolean archived;
        public String name;
        public String es;
        public String blurb;
        public String blurbEs;
        /** the kind of cosmetic it holds */
        public String kind;
        public CareerCabinet cabinet;
        /** what finishing it gives, and its title */
        public CareerProgress.CareerCosmetic reward;
        public CareerProgress.CareerCosmetic title;
        public List<CareerMachineSet> sets = new ArrayList<>();
    }

    /** The shop: every machine, the player's tokens and what they've pulled. */
    public static class CareerMachines {
        public int tokens;
        public int coins;
        /** coins a token costs, and the bundles sold */
        public int tokenPrice;
        public List<Integer> bundles;
        /** newest wave first */
        public List<CareerMachine> machines = new ArrayList<>();
        /** every item pulled, any machine */
        public List<String> owned = new ArrayList<>();
        /** card styles worn: card name to item */
        public Map<String, String> styles = new LinkedHashMap<>();
    }

    /** One capsule a pull gave. */
    public static class CareerPull {
        public String item;
        public String set;
        public String card;
        /** for "mixed" machines: the item's cosmetic kind and display name */
        public String kind;
        public String name;
        /** this capsule finished its set, and the set's reward */
        public boolean setDone;
        public CareerProgress.CareerCosmetic setReward;
        /** this capsule finished the machine, and the machine's rewards */
        public boolean machineDone;
        public List<CareerProgress.CareerCosmetic> machineRewards = new ArrayList<>();
    }

    /** What a pull request gave. */
    public static class CareerPullResult {
        public String machine;
        /** in the order they came out */
        public List<CareerPull> pulls = new ArrayList<>();
        /** tokens left */
        public int tokens;
        /** capsules left in the machine */
        public int left;
    }

    /** Result of redeeming matured Mana@Home swarm credits for capsule tokens (S6). */
    public static class CareerSwarmRedeemResult {
        public String account;
        public int capsuleTokensAwarded;
        public int tokens;
        public double creditSpent;
        public double creditRemaining;
    }

    private static volatile CareerCapsules instance;

    private final List<CareerMachine> machines;
    private final Map<String, CareerMachine> byId = new LinkedHashMap<>();
    private final Map<String, CareerMachineItem> items = new LinkedHashMap<>();
    private final Map<String, CareerMachineSet> setOf = new LinkedHashMap<>();
    private final Map<String, CareerMachine> machineOf = new LinkedHashMap<>();
    /** tests' fixed draw; null rolls {@link CareerDice} by account, machine and pulls so far, as Rust does */
    private Random random;

    CareerCapsules(List<CareerMachine> machines) {
        this.machines = machines;
        for (CareerMachine machine : machines) {
            byId.put(machine.id, machine);
            for (CareerMachineSet set : machine.sets) {
                set.reward = new CareerProgress.CareerCosmetic("sleeve", "set-" + set.id);
                for (CareerMachineItem item : set.items) {
                    items.put(item.id, item);
                    setOf.put(item.id, set);
                    machineOf.put(item.id, machine);
                }
            }
        }
    }

    public static CareerCapsules get() {
        CareerCapsules current = instance;
        if (current == null) {
            synchronized (CareerCapsules.class) {
                current = instance;
                if (current == null) {
                    try {
                        current = load();
                    } catch (IOException e) {
                        throw new IllegalStateException("Capsule machines can't be read", e);
                    }
                    instance = current;
                }
            }
        }
        return current;
    }

    private static class IndexEntry {
        String id;
        int wave;
        Boolean archived;
    }

    private static CareerCapsules load() throws IOException {
        Gson gson = new Gson();
        List<IndexEntry> index = gson.fromJson(text("machines/index.json"), new TypeToken<List<IndexEntry>>() {
        }.getType());
        List<CareerMachine> machines = new ArrayList<>();
        for (IndexEntry entry : index) {
            CareerMachine machine = gson.fromJson(text("machines/" + entry.id + ".json"), CareerMachine.class);
            if (!entry.id.equals(machine.id)) {
                throw new IOException("machines/" + entry.id + ".json holds machine " + machine.id);
            }
            machine.wave = entry.wave;
            machine.archived = Boolean.TRUE.equals(entry.archived) ? Boolean.TRUE : null;
            machines.add(machine);
        }
        String extra = System.getProperty("playmat.extraMachines", "").trim();
        if (!extra.isEmpty()) {
            Set<String> seen = new HashSet<>();
            for (CareerMachine m : machines) {
                seen.add(m.id);
            }
            for (String rawId : extra.split(",")) {
                String id = rawId.trim();
                if (id.isEmpty() || seen.contains(id)) {
                    continue;
                }
                CareerMachine machine = gson.fromJson(text("machines/" + id + ".json"), CareerMachine.class);
                machine.archived = null;
                machines.add(machine);
                seen.add(id);
            }
        }
        machines.sort((a, b) -> {
            int byArchive = Boolean.compare(Boolean.TRUE.equals(a.archived), Boolean.TRUE.equals(b.archived));
            return byArchive != 0 ? byArchive : Integer.compare(b.wave, a.wave);
        });
        return new CareerCapsules(machines);
    }

    private static String text(String name) throws IOException {
        InputStream stream = CareerCapsules.class.getResourceAsStream("/career/" + name);
        if (stream == null) {
            throw new IOException("Missing career resource " + name);
        }
        try (Reader reader = new InputStreamReader(stream, StandardCharsets.UTF_8)) {
            StringBuilder text = new StringBuilder();
            char[] buffer = new char[8192];
            for (int read; (read = reader.read(buffer)) > 0; ) {
                text.append(buffer, 0, read);
            }
            return text.toString();
        }
    }

    /** for tests: a fixed draw */
    void random(Random random) {
        this.random = random;
    }

    public List<CareerMachine> machines() {
        return Collections.unmodifiableList(machines);
    }

    public CareerMachine machine(String id) {
        return id == null ? null : byId.get(id);
    }

    /** every card style: its id to the card it styles and its machine's kind, for the Rust platform service (CareerViewsExport) */
    public Map<String, Map<String, String>> styleExport() {
        Map<String, Map<String, String>> styles = new LinkedHashMap<>();
        for (CareerMachineItem item : items.values()) {
            Map<String, String> style = new LinkedHashMap<>();
            style.put("card", item.card);
            style.put("kind", kindOf(item.id));
            styles.put(item.id, style);
        }
        return styles;
    }

    public CareerMachineItem item(String id) {
        return id == null ? null : items.get(id);
    }

    /**
     * The catalog entries machines add (CareerCosmetics): every capsule item, and every set's sleeve. A machine's own
     * reward and title are ordinary catalog items (cosmetics.json); the catalog gives them their source.
     */
    List<CareerCosmetics.CareerCatalogItem> catalogItems() {
        List<CareerCosmetics.CareerCatalogItem> catalog = new ArrayList<>();
        for (CareerMachine machine : machines) {
            for (CareerMachineSet set : machine.sets) {
                for (CareerMachineItem item : set.items) {
                    String itemKind = itemKind(machine, item);
                    CareerCosmetics.CareerCatalogItem style = new CareerCosmetics.CareerCatalogItem();
                    style.kind = itemKind;
                    style.id = item.id;
                    style.name = item.name != null ? item.name : item.card;
                    style.es = item.es != null ? item.es : style.name;
                    style.rarity = item.rarity != null ? item.rarity : "rare";
                    style.color = item.color != null ? item.color : set.capsule;
                    style.dye = item.dye;
                    style.shades = item.shades;
                    style.light = item.light;
                    style.dark = item.dark;
                    style.ring = item.ring;
                    style.accent = item.accent;
                    style.style = item.style;
                    if (CARD_STYLE.equals(itemKind)) {
                        style.card = item.card;
                        style.treatment = item.treatment;
                        style.frameVariant = item.frameVariant;
                        style.finish = item.finish;
                        style.layers = item.layers;
                    }
                    style.series = set.id;
                    style.sources.add(new CareerCosmetics.CareerCosmeticSource("capsule", machine.id, 0));
                    catalog.add(style);
                }
                CareerCosmetics.CareerCatalogItem sleeve = new CareerCosmetics.CareerCatalogItem();
                sleeve.kind = set.reward.kind;
                sleeve.id = set.reward.id;
                sleeve.name = set.name;
                sleeve.es = set.es;
                sleeve.rarity = "mythic";
                sleeve.color = set.capsule;
                sleeve.series = set.id;
                sleeve.sources.add(new CareerCosmetics.CareerCosmeticSource("capsuleSet", machine.id, 0));
                catalog.add(sleeve);
            }
        }
        return catalog;
    }

    // ---- tokens

    /** gives (or, negative, takes) tokens, logged; inside the caller's transaction */
    static void addTokens(CareerStore store, String user, int amount, String reason, long now) throws SQLException {
        if (amount == 0) {
            return;
        }
        store.addProfileInt(user, "capsule_tokens", amount);
        store.logTokens(user, amount, reason, now);
    }

    // ---- the shop

    public CareerMachines shop(String user) throws SQLException {
        CareerStore store = CareerStore.get();
        CareerService.ensureProfile(store, user, System.currentTimeMillis());
        CareerProfile profile = store.profile(user);
        CareerMachines shop = new CareerMachines();
        shop.tokens = profile.capsuleTokens;
        shop.coins = profile.coins;
        shop.tokenPrice = CareerRewards.get().capsules().tokenPrice;
        shop.bundles = BUNDLES;
        shop.machines.addAll(machines);
        shop.owned.addAll(owned(store, user));
        shop.styles.putAll(store.cardStyles(user));
        return shop;
    }

    /** every machine item the account has */
    private List<String> owned(CareerStore store, String user) throws SQLException {
        List<String> owned = new ArrayList<>();
        for (String[] unlock : store.unlocks(user)) {
            if (items.containsKey(unlock[1]) && kindOf(unlock[1]).equals(unlock[0])) {
                owned.add(unlock[1]);
            }
        }
        return owned;
    }

    static String itemKind(CareerMachine machine, CareerMachineItem item) {
        if (item != null && item.kind != null && !item.kind.isEmpty()) {
            return item.kind;
        }
        return machine == null ? "" : machine.kind;
    }

    private String kindOf(String item) {
        return itemKind(machineOf.get(item), items.get(item));
    }

    /** Buys tokens with coins, in one of the shop's bundles. */
    public CareerProfile buyTokens(String user, int count) throws SQLException, CareerService.CareerException {
        if (!BUNDLES.contains(count)) {
            throw new CareerService.CareerException("Tokens come in bundles of " + BUNDLES + ".");
        }
        CareerStore store = CareerStore.get();
        int price = CareerRewards.get().capsules().tokenPrice * count;
        CareerService.refusing(() -> store.transaction(() -> {
            long now = System.currentTimeMillis();
            CareerService.ensureProfile(store, user, now);
            CareerProfile profile = store.profile(user);
            if (profile.coins < price) {
                throw new SQLException(new CareerService.CareerException(
                        count + (count == 1 ? " token costs " : " tokens cost ") + price + " coins; you have " + profile.coins + "."));
            }
            store.addCoins(user, -price);
            addTokens(store, user, count, "bought", now);
            return null;
        }));
        return store.profile(user);
    }

    /**
     * Pulls up to {@code count} capsules from a machine: each one a different item the player doesn't have, picked
     * at random among those left. A request for more than the machine has left gives (and charges) what's left.
     */
    public CareerPullResult pull(String user, String machineId, int count) throws SQLException, CareerService.CareerException {
        CareerMachine machine = machine(machineId);
        if (machine == null) {
            throw new CareerService.CareerException("There's no machine called " + machineId + ".");
        }
        if (count < 1 || count > MAX_PULLS) {
            throw new CareerService.CareerException("Pull 1 to " + MAX_PULLS + " capsules at a time.");
        }
        CareerStore store = CareerStore.get();
        CareerPullResult result = new CareerPullResult();
        result.machine = machine.id;
        CareerService.refusing(() -> store.transaction(() -> {
            long now = System.currentTimeMillis();
            CareerService.ensureProfile(store, user, now);
            Set<String> owned = new HashSet<>(owned(store, user));
            List<CareerMachineItem> left = new ArrayList<>();
            for (CareerMachineSet set : machine.sets) {
                for (CareerMachineItem item : set.items) {
                    if (!owned.contains(item.id)) {
                        left.add(item);
                    }
                }
            }
            if (left.isEmpty()) {
                throw new SQLException(new CareerService.CareerException("You have every capsule in " + machine.name + "."));
            }
            int pulls = Math.min(count, left.size());
            int tokens = store.profile(user).capsuleTokens;
            if (tokens < pulls) {
                throw new SQLException(new CareerService.CareerException(
                        (pulls == 1 ? "A pull takes a token" : pulls + " pulls take " + pulls + " tokens") + "; you have " + tokens + "."));
            }
            Random draw = random != null ? random
                    : CareerDice.roll(store, "pull/" + CareerStore.key(user) + "/" + machine.id + "/" + store.pulls(user, machine.id).size());
            addTokens(store, user, -pulls, "pull " + machine.id, now);
            for (int index = 0; index < pulls; index++) {
                CareerMachineItem item = left.remove(draw.nextInt(left.size()));
                String itemKind = itemKind(machine, item);
                store.addUnlock(user, itemKind, item.id, now);
                store.addPull(user, machine.id, item.id, now);
                owned.add(item.id);
                CareerMachineSet set = setOf.get(item.id);
                CareerPull pull = new CareerPull();
                pull.item = item.id;
                pull.set = set.id;
                pull.card = item.card;
                if ("mixed".equals(machine.kind)) {
                    pull.kind = itemKind;
                    pull.name = item.name != null ? item.name : item.card;
                }
                if (set.items.stream().allMatch(one -> owned.contains(one.id))) {
                    pull.setDone = true;
                    pull.setReward = set.reward;
                    store.addUnlock(user, set.reward.kind, set.reward.id, now);
                    store.addStat(user, "capsule_sets", 1);
                }
                if (left.isEmpty()) {
                    pull.machineDone = true;
                    for (CareerProgress.CareerCosmetic reward : new CareerProgress.CareerCosmetic[]{machine.reward, machine.title}) {
                        if (reward != null) {
                            store.addUnlock(user, reward.kind, reward.id, now);
                            pull.machineRewards.add(reward);
                        }
                    }
                    store.addStat(user, "capsule_machines", 1);
                }
                result.pulls.add(pull);
            }
            store.addStat(user, "capsules_pulled", pulls);
            CareerProgress.get().achievementsIn(store, user, null, null, now);
            result.tokens = store.profile(user).capsuleTokens;
            result.left = left.size();
            return null;
        }));
        return result;
    }

    /** Wears a card style on its card, or takes the card's style off (a null item). */
    public Map<String, String> equipStyle(String user, String card, String itemId) throws SQLException, CareerService.CareerException {
        if (card == null || card.isEmpty()) {
            throw new CareerService.CareerException("Which card?");
        }
        CareerStore store = CareerStore.get();
        if (itemId != null) {
            CareerMachineItem item = item(itemId);
            if (item == null || item.card == null || !item.card.equals(card)) {
                throw new CareerService.CareerException("That style isn't for " + card + ".");
            }
            if (!owned(store, user).contains(itemId)) {
                throw new CareerService.CareerException("Pull that style from its machine first.");
            }
        }
        store.setCardStyle(user, card, itemId);
        return store.cardStyles(user);
    }

    /** the card styles an account wears that it still owns: card name to item, for its look */
    public Map<String, String> worn(String user) throws SQLException {
        CareerStore store = CareerStore.get();
        Set<String> owned = new HashSet<>(owned(store, user));
        Map<String, String> worn = new LinkedHashMap<>();
        for (Map.Entry<String, String> style : store.cardStyles(user).entrySet()) {
            CareerMachineItem item = item(style.getValue());
            if (item != null && item.card != null && item.card.equals(style.getKey()) && owned.contains(item.id)) {
                worn.put(style.getKey(), item.id);
            }
        }
        return worn;
    }

    /**
     * Redeems matured Mana@Home swarm credits for Playmat cosmetic capsule tokens via the coordinator bridge
     * (`POST /api/v1/bridge/redeem`, S6). Requires `SWARM_BRIDGE_SECRET` to be configured on both servers.
     */
    public CareerSwarmRedeemResult redeemSwarmCredits(String user, String workerToken) throws SQLException, CareerService.CareerException {
        if (workerToken == null || workerToken.trim().isEmpty()) {
            throw new CareerService.CareerException("Enter your Mana@Home worker token.");
        }
        String secret = System.getProperty("mana.bridgeSecret", System.getenv("SWARM_BRIDGE_SECRET"));
        if (secret == null || secret.trim().isEmpty()) {
            throw new CareerService.CareerException("Mana@Home credit redemption is not configured on this server.");
        }
        String baseUrl = System.getProperty("mana.coordinatorUrl", System.getenv("MANA_COORDINATOR_URL"));
        if (baseUrl == null || baseUrl.trim().isEmpty()) {
            baseUrl = "https://mana.deimos.studio";
        }
        baseUrl = baseUrl.replaceAll("/+$", "");

        Gson gson = new Gson();
        JsonObject payload = new JsonObject();
        payload.addProperty("worker_token", workerToken.trim());
        payload.addProperty("playmat_user", user);

        int statusCode;
        String responseBody;
        HttpURLConnection conn = null;
        try {
            conn = (HttpURLConnection) new URL(baseUrl + "/api/v1/bridge/redeem").openConnection();
            conn.setRequestMethod("POST");
            conn.setConnectTimeout(10_000);
            conn.setReadTimeout(15_000);
            conn.setDoOutput(true);
            conn.setRequestProperty("Content-Type", "application/json");
            conn.setRequestProperty("User-Agent", "playmat-server");
            conn.setRequestProperty("X-Swarm-Bridge-Secret", secret.trim());
            byte[] outBytes = gson.toJson(payload).getBytes(StandardCharsets.UTF_8);
            try (OutputStream out = conn.getOutputStream()) {
                out.write(outBytes);
            }
            statusCode = conn.getResponseCode();
            InputStream stream = statusCode >= 400 ? conn.getErrorStream() : conn.getInputStream();
            responseBody = readUtf8(stream);
        } catch (IOException e) {
            throw new CareerService.CareerException("Could not reach Mana@Home coordinator: " + e.getMessage());
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
        }

        if (statusCode < 200 || statusCode >= 300) {
            String msg = "Coordinator returned HTTP " + statusCode;
            try {
                JsonObject err = JsonParser.parseString(responseBody).getAsJsonObject();
                if (err.has("error")) {
                    msg = err.get("error").getAsString();
                }
            } catch (Exception ignored) {
                // plain text body
            }
            throw new CareerService.CareerException(msg);
        }

        JsonObject body = JsonParser.parseString(responseBody).getAsJsonObject();
        String account = body.has("account") ? body.get("account").getAsString() : "";
        int awarded = body.has("capsule_tokens") ? body.get("capsule_tokens").getAsInt() : 0;
        double spent = body.has("credit_spent") ? body.get("credit_spent").getAsDouble() : 0.0;
        double remaining = body.has("credit_remaining") ? body.get("credit_remaining").getAsDouble() : 0.0;
        long redemptionId = body.has("redemption_id") && !body.get("redemption_id").isJsonNull()
                ? body.get("redemption_id").getAsLong() : 0L;

        CareerStore store = CareerStore.get();
        CareerSwarmRedeemResult result = new CareerSwarmRedeemResult();
        result.account = account;
        result.capsuleTokensAwarded = awarded;
        result.creditSpent = spent;
        result.creditRemaining = remaining;

        CareerService.refusing(() -> store.transaction(() -> {
            long now = System.currentTimeMillis();
            CareerService.ensureProfile(store, user, now);
            if (awarded > 0) {
                addTokens(store, user, awarded, "mana@home " + account + " #" + redemptionId, now);
            }
            result.tokens = store.profile(user).capsuleTokens;
            return null;
        }));
        return result;
    }

    private static String readUtf8(InputStream stream) throws IOException {
        if (stream == null) {
            return "";
        }
        try (InputStream in = stream) {
            ByteArrayOutputStream buf = new ByteArrayOutputStream();
            byte[] chunk = new byte[4096];
            int n;
            while ((n = in.read(chunk)) != -1) {
                buf.write(chunk, 0, n);
            }
            return new String(buf.toByteArray(), StandardCharsets.UTF_8);
        }
    }
}
