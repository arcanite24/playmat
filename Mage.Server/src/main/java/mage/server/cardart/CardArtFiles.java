package mage.server.cardart;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;
import org.apache.log4j.Logger;

import java.io.IOException;
import java.io.OutputStream;
import java.sql.SQLException;

/**
 * {@code GET /card-art/<id>} on the server's public listener ({@link mage.server.support.SupportHooks}): the pictures
 * players uploaded for their cards. An id is the hash of the picture's bytes, so a picture never changes and browsers
 * keep it for good; apps on another origin may use it too. A game shows many at once, so there is no rate limit.
 */
public final class CardArtFiles {

    private static final Logger logger = Logger.getLogger(CardArtFiles.class);
    private static final String PATH = "/card-art/";

    private CardArtFiles() {
    }

    public static void serve(HttpServer server) {
        server.createContext(PATH, exchange -> {
            try {
                answer(exchange);
            } catch (SQLException | RuntimeException e) {
                logger.error("Card art picture failed", e);
                exchange.sendResponseHeaders(500, -1);
            } finally {
                exchange.close();
            }
        });
    }

    private static void answer(HttpExchange exchange) throws IOException, SQLException {
        String method = exchange.getRequestMethod();
        exchange.getResponseHeaders().set("Access-Control-Allow-Origin", "*");
        if (!"GET".equals(method) && !"HEAD".equals(method)) {
            exchange.getResponseHeaders().set("Allow", "GET, HEAD");
            exchange.sendResponseHeaders(405, -1);
            return;
        }
        CardArtStore.Picture picture = CardArtStore.get().picture(exchange.getRequestURI().getPath().substring(PATH.length()));
        if (picture == null) {
            exchange.getResponseHeaders().set("Cache-Control", "no-store");
            exchange.sendResponseHeaders(404, -1);
            return;
        }
        exchange.getResponseHeaders().set("Content-Type", picture.type);
        exchange.getResponseHeaders().set("Cache-Control", "public, max-age=31536000, immutable");
        exchange.getResponseHeaders().set("X-Content-Type-Options", "nosniff");
        exchange.getResponseHeaders().set("Cross-Origin-Resource-Policy", "cross-origin");
        if ("HEAD".equals(method)) {
            exchange.sendResponseHeaders(200, -1);
            return;
        }
        exchange.sendResponseHeaders(200, picture.bytes.length);
        try (OutputStream out = exchange.getResponseBody()) {
            out.write(picture.bytes);
        }
    }
}
