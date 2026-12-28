package mage.server.websocket.api;

import com.google.gson.JsonElement;
import mage.server.AuthorizedUser;
import mage.server.admin.RuntimeSettings;
import mage.server.admin.StaffRole;
import mage.server.cardart.CardArt;
import mage.server.cardart.CardArtStore;
import mage.server.cardart.PlayerCardArt;
import mage.server.support.SupportHooks;
import mage.server.websocket.rpc.RpcException;
import mage.server.websocket.rpc.RpcMethod;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.List;

import static mage.server.websocket.rpc.RpcParam.Type.ARRAY;
import static mage.server.websocket.rpc.RpcParam.Type.BOOLEAN;
import static mage.server.websocket.rpc.RpcParam.Type.STRING;
import static mage.server.websocket.rpc.RpcParam.of;
import static mage.server.websocket.rpc.RpcParam.optional;

/**
 * Web client bridge: players' own card art. An account uploads a picture for a card, everyone at the table sees it on
 * that player's cards, and staff can take one down. The pictures themselves are files at {@code /card-art/<picture>}
 * ({@link mage.server.cardart.CardArtFiles}). playmat-platform's card_art.rs answers the same calls.
 */
final class CardArtApi {

    /** names asked about at once, at most */
    static final int MAX_NAMES = 16;

    private CardArtApi() {
    }

    /** Players can upload card art: accounts are on, staff haven't turned it off and the pictures can be served. */
    static boolean on(ApiContext ctx) {
        try {
            return AccessApi.accounts(ctx) && RuntimeSettings.get().cardArtOn() && SupportHooks.serving();
        } catch (IllegalStateException e) {
            return false;
        }
    }

    static List<RpcMethod> methods(ApiContext ctx) {
        return Arrays.asList(
                RpcMethod.named("cardArtUpload")
                        .params(of("card", STRING), of("data", STRING), of("fullCard", BOOLEAN))
                        .returns("CardArt")
                        .doc("Keep a picture for a card (by its English name) on the signed-in account, in place of an earlier one: a still WebP or JPEG in base64, "
                                + CardArtStore.MAX_BYTES / 1024 + " KB at most, " + CardArtStore.MAX_PICTURES + " cards per account. fullCard: a finished card with its own frame, "
                                + "not just the artwork. Everyone at the table sees it on that player's cards; its file is at /card-art/<picture>. "
                                + "Only on servers with accounts, unless staff turned it off.")
                        .handler(call -> {
                            AuthorizedUser account = MyAccountApi.account(ctx, call);
                            if (!on(ctx)) {
                                throw RpcException.notAuthorized("Card art uploads are off on this server");
                            }
                            String card = call.string(0);
                            String data = call.string(1);
                            boolean fullCard = call.bool(2);
                            if (data.length() > CardArtStore.MAX_BYTES / 3 * 4 + 8) {
                                throw RpcException.invalidParams("The picture is too large (" + CardArtStore.MAX_BYTES / 1024 + " KB at most)");
                            }
                            byte[] bytes;
                            try {
                                bytes = Base64.getDecoder().decode(data);
                            } catch (IllegalArgumentException e) {
                                throw RpcException.invalidParams("The picture isn't base64");
                            }
                            return SupportApi.support(() -> CardArtStore.get()
                                    .upload(account.getName(), card, bytes, fullCard, System.currentTimeMillis()));
                        }),

                RpcMethod.named("cardArtRemove")
                        .params(of("card", STRING))
                        .returns("boolean")
                        .doc("Take the signed-in account's picture off a card; false when it had none. Works with uploads turned off too.")
                        .handler(call -> {
                            AuthorizedUser account = MyAccountApi.account(ctx, call);
                            String card = call.string(0);
                            return SupportApi.support(() -> CardArtStore.get().remove(account.getName(), card));
                        }),

                RpcMethod.named("cardArtOf")
                        .params(of("names", ARRAY).typed("string[]"))
                        .returns("PlayerCardArt[]")
                        .doc("The card art of these players (" + MAX_NAMES + " at most), your own included when you ask for your name; "
                                + "players without any are left out, and everyone is while uploads are off.")
                        .handler(call -> {
                            ctx.sessions.userName(call.sessionId()).orElseThrow(() -> RpcException.notAuthorized("Sign in first"));
                            JsonElement raw = call.raw(0);
                            if (raw == null || !raw.isJsonArray()) {
                                throw RpcException.invalidParams("names is a list of player names");
                            }
                            List<PlayerCardArt> players = new ArrayList<>();
                            if (!on(ctx)) {
                                return players;
                            }
                            int asked = 0;
                            for (JsonElement name : raw.getAsJsonArray()) {
                                if (!name.isJsonPrimitive() || asked++ >= MAX_NAMES) {
                                    continue;
                                }
                                PlayerCardArt player = new PlayerCardArt();
                                player.name = name.getAsString().trim();
                                player.art = SupportApi.support(() -> CardArtStore.get().of(player.name));
                                if (!player.art.isEmpty()) {
                                    players.add(player);
                                }
                            }
                            return players;
                        }),

                RpcMethod.named("adminCardArt")
                        .params(optional("userName", STRING))
                        .returns("CardArt[]")
                        .doc("Staff (moderator): the newest card art uploads with whose they are, of one account or of everyone.")
                        .handler(call -> {
                            Staff.require(ctx, call, StaffRole.MODERATOR);
                            String name = call.optString(0, "");
                            return SupportApi.support(() -> CardArtStore.get().listed(name));
                        }),

                RpcMethod.named("adminCardArtRemove")
                        .params(of("userName", STRING), of("card", STRING), of("reason", STRING))
                        .returns("boolean")
                        .doc("Staff (moderator): take a player's picture off a card, with the reason for the audit log. False when it was gone already.")
                        .handler(call -> {
                            String actor = Staff.require(ctx, call, StaffRole.MODERATOR);
                            String name = call.string(0).trim();
                            String card = call.string(1).trim();
                            String reason = call.string(2).trim();
                            if (reason.isEmpty()) {
                                throw RpcException.invalidParams("Say why; it goes in the audit log");
                            }
                            boolean removed = SupportApi.support(() -> CardArtStore.get().remove(name, card));
                            if (removed) {
                                Staff.audit(actor, "cardart.remove", name, card, reason);
                            }
                            return removed;
                        })
        );
    }

    /** For the account's export: the pictures' names and dates. */
    static List<CardArt> export(String account) {
        try {
            return CardArtStore.get().of(account);
        } catch (java.sql.SQLException | IllegalStateException e) {
            return new ArrayList<>();
        }
    }
}
