package app.teamy.git;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

/** Read-only v1 API. A review credential is retained only while the app is running. */
final class ReviewApi {
    private static final int MAX_BYTES = 4 * 1024 * 1024;
    private final URI origin;
    private final String token;

    ReviewApi(String origin, String token) {
        this.origin = validateOrigin(origin);
        if (!token.matches("[0-9A-Fa-f]{64}")) {
            throw new IllegalArgumentException("Enter the 64-character review token from Teamy Desktop.");
        }
        this.token = token;
    }

    static String[] parseConnectionString(CharSequence value) {
        if (value == null || value.length() > 512) {
            throw new IllegalArgumentException("Copy a Teamy Git connection string first.");
        }
        String[] fields = value.toString().trim().split("\\s+", 4);
        if (fields.length != 3 || !fields[0].equals("teamy-git:v1")
                || !fields[2].matches("[0-9A-Fa-f]{64}")) {
            throw new IllegalArgumentException("That is not a valid Teamy Git connection string.");
        }
        return new String[] {validateOrigin(fields[1]).toString(), fields[2]};
    }

    static URI validateOrigin(String value) {
        URI uri;
        try {
            uri = URI.create(value.trim());
        } catch (IllegalArgumentException ex) {
            throw new IllegalArgumentException("Enter the desktop's Tailscale HTTPS address.");
        }
        if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null
                || !uri.getHost().toLowerCase(Locale.ROOT).endsWith(".ts.net")
                || uri.getRawUserInfo() != null || uri.getRawQuery() != null || uri.getRawFragment() != null
                || !("".equals(uri.getRawPath()) || "/".equals(uri.getRawPath()))
                || (uri.getPort() != -1 && (uri.getPort() < 1 || uri.getPort() > 65535))) {
            throw new IllegalArgumentException("Use the HTTPS .ts.net server address, without a path.");
        }
        return URI.create("https://" + uri.getRawAuthority());
    }

    JSONObject review() throws Exception {
        return get("/v1/review");
    }

    JSONObject diff(int id, int offset) throws Exception {
        if (id < 0 || offset < 0) throw new IllegalArgumentException("Invalid diff page.");
        return get("/v1/diff/" + id + "?offset=" + offset);
    }

    JSONObject context(int file, int gap, int offset) throws Exception {
        if (file < 0 || gap < 0 || offset < 0) throw new IllegalArgumentException("Invalid context page.");
        return get("/v1/context/" + file + "/" + gap + "?offset=" + offset);
    }

    private JSONObject get(String path) throws Exception {
        HttpsURLConnection connection = (HttpsURLConnection) origin.resolve(path).toURL().openConnection();
        connection.setConnectTimeout(7000);
        connection.setReadTimeout(9500);
        connection.setInstanceFollowRedirects(false);
        connection.setUseCaches(false);
        connection.setRequestProperty("Authorization", "Bearer " + token);
        connection.setRequestProperty("Accept", "application/json");
        try {
            int code = connection.getResponseCode();
            if (code == 401 || code == 403) throw new IOException("Desktop rejected the review token.");
            if (code != 200) throw new IOException("Desktop returned HTTP " + code + ".");
            try (InputStream in = connection.getInputStream()) {
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[8192];
                for (int n; (n = in.read(buffer)) != -1;) {
                    if (bytes.size() + n > MAX_BYTES) throw new IOException("Desktop returned a page that is too large.");
                    bytes.write(buffer, 0, n);
                }
                return new JSONObject(new String(bytes.toByteArray(), StandardCharsets.UTF_8));
            }
        } finally {
            connection.disconnect();
        }
    }
}
