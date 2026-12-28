package mage.server.cardart;

import java.nio.charset.StandardCharsets;

/**
 * What an uploaded picture really is, from its own bytes: a still WebP or JPEG of a sensible size. Anything else is
 * refused, whatever the client called it, since other players' browsers will open it. Same rules as playmat-platform's
 * card_art.rs.
 */
final class PictureCheck {

    static final int MAX_BYTES = 512 * 1024;
    static final int MAX_SIDE = 1600;
    static final int MIN_SIDE = 100;

    private PictureCheck() {
    }

    /**
     * @return the picture's content type
     * @throws IllegalArgumentException why it can't be used, for the player
     */
    static String type(byte[] bytes) {
        if (bytes.length > MAX_BYTES) {
            throw new IllegalArgumentException("The picture is too large (" + bytes.length / 1024 + " KB, " + MAX_BYTES / 1024 + " KB at most)");
        }
        String type = null;
        int[] size = null;
        if (bytes.length > 12 && ascii(bytes, 0, "RIFF") && ascii(bytes, 8, "WEBP")) {
            type = "image/webp";
            size = webpSize(bytes);
        } else if (bytes.length > 3 && at(bytes, 0) == 0xff && at(bytes, 1) == 0xd8 && at(bytes, 2) == 0xff) {
            type = "image/jpeg";
            size = jpegSize(bytes);
        }
        if (size == null) {
            throw new IllegalArgumentException("The picture must be a WebP or JPEG image");
        }
        if (Math.max(size[0], size[1]) > MAX_SIDE || Math.min(size[0], size[1]) < MIN_SIDE) {
            throw new IllegalArgumentException("The picture's sides must be " + MIN_SIDE + " to " + MAX_SIDE
                    + " pixels (it is " + size[0] + " \u00d7 " + size[1] + ")");
        }
        return type;
    }

    private static int[] webpSize(byte[] b) {
        if (b.length < 30) {
            return null;
        }
        if (ascii(b, 12, "VP8 ") && at(b, 23) == 0x9d && at(b, 24) == 0x01 && at(b, 25) == 0x2a) {
            return new int[]{(at(b, 26) | at(b, 27) << 8) & 0x3fff, (at(b, 28) | at(b, 29) << 8) & 0x3fff};
        }
        if (ascii(b, 12, "VP8L") && at(b, 20) == 0x2f) {
            int bits = at(b, 21) | at(b, 22) << 8 | at(b, 23) << 16 | at(b, 24) << 24;
            return new int[]{(bits & 0x3fff) + 1, (bits >>> 14 & 0x3fff) + 1};
        }
        // the animation flag: a card holds still
        if (ascii(b, 12, "VP8X") && (at(b, 20) & 0x02) == 0) {
            return new int[]{(at(b, 24) | at(b, 25) << 8 | at(b, 26) << 16) + 1, (at(b, 27) | at(b, 28) << 8 | at(b, 29) << 16) + 1};
        }
        return null;
    }

    private static int[] jpegSize(byte[] b) {
        int i = 2;
        while (i + 9 < b.length) {
            if (at(b, i) != 0xff) {
                return null;
            }
            int marker = at(b, i + 1);
            if (marker == 0xff) {
                // fill bytes before a marker
                i++;
            } else if (marker >= 0xc0 && marker <= 0xcf && marker != 0xc4 && marker != 0xc8 && marker != 0xcc) {
                // a frame header (C4, C8 and CC are tables)
                return new int[]{at(b, i + 7) << 8 | at(b, i + 8), at(b, i + 5) << 8 | at(b, i + 6)};
            } else if (marker == 0xd9 || marker == 0xda) {
                // the picture's data before any frame header
                return null;
            } else {
                i += 2 + (at(b, i + 2) << 8 | at(b, i + 3));
            }
        }
        return null;
    }

    private static int at(byte[] bytes, int index) {
        return bytes[index] & 0xff;
    }

    private static boolean ascii(byte[] bytes, int from, String text) {
        byte[] expected = text.getBytes(StandardCharsets.US_ASCII);
        for (int i = 0; i < expected.length; i++) {
            if (bytes[from + i] != expected[i]) {
                return false;
            }
        }
        return true;
    }
}
