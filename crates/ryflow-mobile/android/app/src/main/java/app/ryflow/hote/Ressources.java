package app.ryflow.hote;

import android.content.res.AssetManager;
import android.webkit.WebResourceResponse;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.util.HashMap;
import java.util.Map;

/** Les fichiers de l'interface, rangés dans l'application. */
final class Ressources {
    private static final Map<String, String> GENRES = Map.ofEntries(
            Map.entry("html", "text/html"), Map.entry("js", "text/javascript"), Map.entry("css", "text/css"),
            Map.entry("ry", "text/plain"), Map.entry("json", "application/json"), Map.entry("wasm", "application/wasm"),
            Map.entry("webmanifest", "application/manifest+json"), Map.entry("svg", "image/svg+xml"),
            Map.entry("png", "image/png"), Map.entry("jpg", "image/jpeg"), Map.entry("jpeg", "image/jpeg"),
            Map.entry("webp", "image/webp"), Map.entry("avif", "image/avif"), Map.entry("gif", "image/gif"),
            Map.entry("mp4", "video/mp4"), Map.entry("mp3", "audio/mpeg"), Map.entry("m4a", "audio/mp4"),
            Map.entry("woff2", "font/woff2"), Map.entry("ttf", "font/ttf"), Map.entry("otf", "font/otf"));

    private Ressources() {}

    static WebResourceResponse lire(AssetManager fichiers, File recue, String chemin, String morceau) {
        String nom = chemin == null || chemin.equals("/") ? "/index.html" : chemin;
        String genre = GENRES.getOrDefault(nom.substring(nom.lastIndexOf('.') + 1), "application/octet-stream");
        String lettres = genre.startsWith("text/") || genre.endsWith("json") ? "utf-8" : null;
        Map<String, String> entetes = new HashMap<>();
        entetes.put("Cache-Control", "no-cache");
        entetes.put("Permissions-Policy", "{{policy}}");
        try {
            // Le système refuse lui-même de sortir du dossier de l'application ; ici, c'est à nous de le faire.
            InputStream contenu = recue == null ? fichiers.open("web" + nom) : new FileInputStream(dedans(recue, nom));
            if (morceau == null || !morceau.matches("bytes=\\d{1,9}-\\d{0,9}")) {
                return new WebResourceResponse(genre, lettres, 200, "OK", entetes, contenu);
            }
            // Un lecteur de vidéo ou de son demande un fichier par morceaux.
            byte[] tout = tout(contenu);
            String[] bornes = morceau.substring(6).split("-", -1);
            int de = Integer.parseInt(bornes[0]);
            int a = bornes[1].isEmpty() ? tout.length - 1 : Math.min(Integer.parseInt(bornes[1]), tout.length - 1);
            if (de > a) {
                return new WebResourceResponse(genre, lettres, 416, "Range Not Satisfiable", entetes, vide());
            }
            entetes.put("Content-Range", "bytes " + de + "-" + a + "/" + tout.length);
            entetes.put("Accept-Ranges", "bytes");
            return new WebResourceResponse(genre, lettres, 206, "Partial Content", entetes, new ByteArrayInputStream(tout, de, a - de + 1));
        } catch (IOException absent) {
            return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", entetes, vide());
        }
    }

    private static File dedans(File dossier, String nom) throws IOException {
        File la = new File(dossier, nom);
        if (!la.getCanonicalPath().startsWith(dossier.getCanonicalPath() + File.separator)) {
            throw new IOException(nom);
        }
        return la;
    }

    static byte[] tout(InputStream contenu) throws IOException {
        ByteArrayOutputStream tout = new ByteArrayOutputStream();
        byte[] part = new byte[16384];
        try (contenu) {
            for (int n = contenu.read(part); n > 0; n = contenu.read(part)) {
                tout.write(part, 0, n);
            }
        }
        return tout.toByteArray();
    }

    private static InputStream vide() {
        return new ByteArrayInputStream(new byte[0]);
    }
}
