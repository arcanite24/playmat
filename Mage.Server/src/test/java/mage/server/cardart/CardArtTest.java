package mage.server.cardart;

import com.sun.net.httpserver.HttpServer;
import org.junit.jupiter.api.AfterEach;
import org.junit.jupiter.api.BeforeEach;
import org.junit.jupiter.api.Test;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

import static org.assertj.core.api.Assertions.assertThat;
import static org.assertj.core.api.Assertions.assertThatThrownBy;

/**
 * Players' card art: which pictures are taken, one per card and account, shared and dropped with their last user, and
 * served over HTTP. The same cases as playmat-platform's card_art.rs.
 */
public class CardArtTest {

    private CardArtStore store;

    @BeforeEach
    void open() throws Exception {
        store = new CardArtStore("jdbc:sqlite::memory:");
    }

    @AfterEach
    void close() throws Exception {
        CardArtStore.use(null);
        store.close();
    }

    /** a JPEG's headers, as far as the check reads, with {@code fill} to tell pictures apart */
    private static byte[] jpeg(int width, int height, int fill) {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        for (int b : new int[]{0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 0x11, 8,
                height >> 8, height & 0xff, width >> 8, width & 0xff}) {
            out.write(b);
        }
        for (int i = 0; i < 40; i++) {
            out.write(fill);
        }
        return out.toByteArray();
    }

    private static byte[] webp(String chunk, int... body) {
        byte[] bytes = new byte[60];
        System.arraycopy("RIFF".getBytes(StandardCharsets.US_ASCII), 0, bytes, 0, 4);
        System.arraycopy(("WEBP" + chunk).getBytes(StandardCharsets.US_ASCII), 0, bytes, 8, 8);
        for (int i = 0; i < body.length; i++) {
            bytes[20 + i] = (byte) body[i];
        }
        return bytes;
    }

    @Test
    void onlyStillPicturesOfACardLikeSize() {
        assertThat(PictureCheck.type(jpeg(745, 1040, 0))).isEqualTo("image/jpeg");
        // 745 x 1040 in each of WebP's three forms
        assertThat(PictureCheck.type(webp("VP8 ", 0, 0, 0, 0x9d, 1, 0x2a, 0xe9, 2, 0x10, 4))).isEqualTo("image/webp");
        int bits = 744 | 1039 << 14;
        assertThat(PictureCheck.type(webp("VP8L", 0x2f, bits, bits >> 8, bits >> 16, bits >> 24))).isEqualTo("image/webp");
        assertThat(PictureCheck.type(webp("VP8X", 0, 0, 0, 0, 0xe8, 2, 0, 0x0f, 4, 0))).isEqualTo("image/webp");

        assertThatThrownBy(() -> PictureCheck.type(webp("VP8X", 2, 0, 0, 0, 0xe8, 2, 0, 0x0f, 4, 0))).as("animated")
                .isInstanceOf(IllegalArgumentException.class);
        assertThatThrownBy(() -> PictureCheck.type(jpeg(20000, 20000, 0))).hasMessageContaining("20000");
        assertThatThrownBy(() -> PictureCheck.type(jpeg(10, 1040, 0))).isInstanceOf(IllegalArgumentException.class);
        assertThatThrownBy(() -> PictureCheck.type("<svg xmlns='http://www.w3.org/2000/svg'/>".getBytes(StandardCharsets.UTF_8)))
                .hasMessageContaining("WebP or JPEG");
        assertThatThrownBy(() -> PictureCheck.type(new byte[0])).isInstanceOf(IllegalArgumentException.class);
        assertThatThrownBy(() -> PictureCheck.type(new byte[]{(byte) 0xff, (byte) 0xd8, (byte) 0xff})).isInstanceOf(IllegalArgumentException.class);
        assertThatThrownBy(() -> PictureCheck.type(new byte[PictureCheck.MAX_BYTES + 1])).hasMessageContaining("too large");
    }

    @Test
    void onePicturePerCardAndAccount() throws Exception {
        CardArt first = store.upload("Alice", " Sol Ring ", jpeg(745, 1040, 1), true, 5);
        assertThat(first.card).isEqualTo("Sol Ring");
        assertThat(store.of("ALICE")).extracting(art -> art.picture).containsExactly(first.picture);
        assertThat(store.of("ALICE").get(0).fullCard).isTrue();
        assertThat(store.of("ALICE").get(0).account).as("for staff only").isNull();

        CardArt second = store.upload("alice", "Sol Ring", jpeg(745, 1040, 2), false, 6);
        assertThat(store.of("Alice")).extracting(art -> art.picture).containsExactly(second.picture);
        assertThat(store.picture(first.picture)).as("the replaced picture's bytes go").isNull();

        assertThat(store.remove("Bob", "Sol Ring")).isFalse();
        assertThat(store.listed("")).extracting(art -> art.account).containsExactly("alice");
        assertThat(store.remove("Alice", "Sol Ring")).isTrue();
        assertThat(store.of("Alice")).isEmpty();
        assertThat(store.picture(second.picture)).isNull();
        assertThatThrownBy(() -> store.upload("Alice", " ", jpeg(745, 1040, 1), true, 5)).isInstanceOf(IllegalArgumentException.class);
    }

    @Test
    void aSharedPictureStaysUntilNobodyUsesIt() throws Exception {
        String id = store.upload("Alice", "Island", jpeg(745, 1040, 3), false, 1).picture;
        assertThat(store.upload("Bob", "Forest", jpeg(745, 1040, 3), false, 2).picture).isEqualTo(id);
        store.deleteUser("alice");
        assertThat(store.of("Alice")).isEmpty();
        assertThat(store.picture(id)).isNotNull();
        store.deleteUser("Bob");
        assertThat(store.picture(id)).isNull();
    }

    @Test
    void anAccountKeepsSoManyPictures() throws Exception {
        for (int i = 0; i < CardArtStore.MAX_PICTURES; i++) {
            store.upload("Alice", "Card " + i, jpeg(745, 1040, 1), false, i);
        }
        assertThatThrownBy(() -> store.upload("Alice", "One more", jpeg(745, 1040, 1), false, 1)).hasMessageContaining("Remove one first");
        // the failed one left no transaction open, and a card that has a picture can still change it
        store.upload("Alice", "Card 0", jpeg(745, 1040, 2), false, 1);
        store.upload("Bob", "One more", jpeg(745, 1040, 1), false, 1);
    }

    @Test
    void picturesAreServedForGood() throws Exception {
        CardArtStore.use(store);
        byte[] bytes = jpeg(745, 1040, 7);
        String id = store.upload("Alice", "Sol Ring", bytes, false, 1).picture;
        HttpServer server = HttpServer.create(new InetSocketAddress(InetAddress.getLoopbackAddress(), 0), 0);
        CardArtFiles.serve(server);
        server.start();
        try {
            HttpURLConnection found = get(server, "GET", id);
            assertThat(found.getResponseCode()).isEqualTo(200);
            assertThat(found.getContentType()).isEqualTo("image/jpeg");
            assertThat(found.getHeaderField("Cache-Control")).contains("immutable");
            assertThat(found.getHeaderField("X-Content-Type-Options")).isEqualTo("nosniff");
            byte[] read = new byte[bytes.length + 1];
            int length = 0;
            try (InputStream in = found.getInputStream()) {
                int n;
                while ((n = in.read(read, length, read.length - length)) > 0) {
                    length += n;
                }
            }
            assertThat(Arrays.copyOf(read, length)).isEqualTo(bytes);
            assertThat(get(server, "HEAD", id).getResponseCode()).isEqualTo(200);
            assertThat(get(server, "DELETE", id).getResponseCode()).isEqualTo(405);
            for (String missing : new String[]{"", "x", "%2e%2e/web_admin.db", id.replace(id.charAt(0), id.charAt(0) == 'a' ? 'b' : 'a')}) {
                assertThat(get(server, "GET", missing).getResponseCode()).as(missing).isEqualTo(404);
            }
        } finally {
            server.stop(0);
        }
    }

    private static HttpURLConnection get(HttpServer server, String method, String id) throws Exception {
        URL url = new URL("http://127.0.0.1:" + server.getAddress().getPort() + "/card-art/" + id);
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setRequestMethod(method);
        return connection;
    }
}
