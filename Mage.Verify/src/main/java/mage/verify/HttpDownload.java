package mage.verify;

import mage.utils.MageVersion;
import org.apache.log4j.Logger;

import java.io.BufferedReader;
import java.io.IOException;
import java.io.InputStream;
import java.io.InputStreamReader;
import java.net.HttpURLConnection;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.URL;
import java.nio.charset.StandardCharsets;

/**
 * Minimal HTTP GET helper for Mage.Verify tools without depending on Mage.Client.
 */
public final class HttpDownload {

    private static final Logger logger = Logger.getLogger(HttpDownload.class);
    private static final MageVersion version = new MageVersion(HttpDownload.class);
    private static final int CONNECT_TIMEOUT_MS = 10000;
    private static final int READ_TIMEOUT_MS = 60000;

    static {
        System.setProperty("com.sun.security.enableAIAcaIssuers", "true");
    }

    private HttpDownload() {
    }

    private static HttpURLConnection open(String resourceUrl) throws IOException, URISyntaxException {
        URI uri = new URI(resourceUrl);
        URL url = new URL(uri.toASCIIString());
        HttpURLConnection connection = (HttpURLConnection) url.openConnection();
        connection.setConnectTimeout(CONNECT_TIMEOUT_MS);
        connection.setReadTimeout(READ_TIMEOUT_MS);
        connection.setRequestProperty(
                "User-Agent",
                String.format("XMage/%s build: %s", version.toString(false), version.getBuildTime())
        );
        return connection;
    }

    /**
     * Download binary data from the given URL. Returns the stream on HTTP 200, or null on error.
     */
    public static InputStream downloadBinary(String resourceUrl) {
        try {
            HttpURLConnection connection = open(resourceUrl);
            connection.connect();
            int status = connection.getResponseCode();
            if (status == HttpURLConnection.HTTP_OK) {
                return connection.getInputStream();
            }
            logger.info(String.format("http request %d %s %s", status, connection.getResponseMessage(), resourceUrl));
            connection.disconnect();
        } catch (IOException | URISyntaxException e) {
            logger.error(e, e);
        }
        return null;
    }

    /**
     * Download UTF-8 text from the given URL. Returns the body on HTTP 200, or empty string on error.
     */
    public static String downloadText(String resourceUrl) {
        HttpURLConnection connection = null;
        try {
            connection = open(resourceUrl);
            connection.connect();
            int status = connection.getResponseCode();
            if (status != HttpURLConnection.HTTP_OK) {
                logger.info(String.format("http request %d %s %s", status, connection.getResponseMessage(), resourceUrl));
                return "";
            }
            StringBuilder out = new StringBuilder();
            try (BufferedReader reader = new BufferedReader(new InputStreamReader(connection.getInputStream(), StandardCharsets.UTF_8))) {
                String line;
                while ((line = reader.readLine()) != null) {
                    out.append(line);
                }
            }
            return out.toString();
        } catch (IOException | URISyntaxException e) {
            logger.error(e, e);
            return "";
        } finally {
            if (connection != null) {
                connection.disconnect();
            }
        }
    }
}
