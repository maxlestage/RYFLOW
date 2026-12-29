package app.ryflow.hote;

import android.content.Context;
import android.content.SharedPreferences;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.MessageDigest;
import java.security.Signature;
import java.security.spec.X509EncodedKeySpec;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Une interface plus récente, reçue sans passer par le magasin : signée par l'auteur, vérifiée
 * fichier par fichier, montrée à l'ouverture suivante, et abandonnée si elle ne démarre pas.
 */
final class MiseAJour {
    private static final String ADRESSE = "{{maj_adresse}}";
    private static final String CLE = "{{maj_cle}}";
    /** Ce que cet hôte sait faire : une interface faite pour un autre attend le magasin. */
    private static final String HOTE = "{{maj_hote}}";
    private static final int PROPRE = {{numero}};
    private static final long TOTAL = 200L << 20;

    private static boolean choisie;
    private static boolean cherchee;
    private static File dossier;

    private MiseAJour() {}

    private static SharedPreferences memoire(Context ici) {
        return ici.getSharedPreferences("miseajour", Context.MODE_PRIVATE);
    }

    private static File rangement(Context ici) {
        return new File(ici.getNoBackupFilesDir(), "miseajour");
    }

    /** Le dossier de l'interface à montrer, ou rien pour celle rangée dans l'application. */
    static synchronized File dossier(Context ici) {
        if (!choisie) {
            choisie = true;
            // Deux ouvertures sans démarrer : cette version ne marche pas ici.
            if (memoire(ici).getInt("essais", 0) >= 2) {
                abandonner(ici);
            } else {
                dossier = choisir(ici);
            }
        }
        return dossier;
    }

    /** La version reçue, si elle est faite pour cet hôte et plus récente que lui. */
    private static File choisir(Context ici) {
        SharedPreferences memoire = memoire(ici);
        int numero = memoire.getInt("numero", 0);
        File la = new File(rangement(ici), String.valueOf(numero));
        if (ADRESSE.isEmpty() || numero <= PROPRE || !HOTE.equals(memoire.getString("hote", "")) || !new File(la, "index.html").isFile()) {
            return null;
        }
        memoire.edit().putInt("essais", memoire.getInt("essais", 0) + 1).commit();
        return la;
    }

    /** L'interface montrée a démarré. */
    static void vivante(Context ici) {
        memoire(ici).edit().putInt("essais", 0).apply();
    }

    /** L'interface reçue ne démarre pas : plus jamais elle, et retour à la précédente. */
    static synchronized void abandonner(Context ici) {
        SharedPreferences memoire = memoire(ici);
        int numero = memoire.getInt("numero", 0);
        memoire.edit().putInt("refusee", Math.max(numero, memoire.getInt("refusee", 0)))
                .putInt("numero", memoire.getInt("avant", 0)).remove("avant").putInt("essais", 0).commit();
        dossier = choisir(ici);
    }

    /** Cherche une version plus récente, une fois par ouverture. */
    static void chercher(Context ici) {
        if (ADRESSE.isEmpty() || cherchee) {
            return;
        }
        cherchee = true;
        new Thread(() -> {
            try {
                recevoir(ici);
            } catch (IOException | GeneralSecurityException | JSONException | RuntimeException plusTard) {
                // Pas de réseau, ou une version qui n'est pas de l'auteur : l'application reste comme elle est.
                android.util.Log.i("ryflow", "mise à jour : " + plusTard);
            }
        }).start();
    }

    private static void recevoir(Context ici) throws IOException, GeneralSecurityException, JSONException {
        String recu = new String(lire(ADRESSE + "miseajour.txt", 2 << 20), StandardCharsets.UTF_8);
        int fin = recu.indexOf('\n');
        if (fin < 0) {
            throw new IOException("illisible");
        }
        byte[] texte = recu.substring(fin + 1).getBytes(StandardCharsets.UTF_8);
        Signature signature = Signature.getInstance("SHA256withECDSA");
        signature.initVerify(KeyFactory.getInstance("EC").generatePublic(new X509EncodedKeySpec(octets(CLE))));
        signature.update(texte);
        if (!signature.verify(octets(recu.substring(0, fin).trim()))) {
            throw new GeneralSecurityException("elle n'est pas signée par l'auteur");
        }
        JSONObject contenu = new JSONObject(new String(texte, StandardCharsets.UTF_8));
        SharedPreferences memoire = memoire(ici);
        int numero = contenu.getInt("number");
        if (!contenu.getString("id").equals(ici.getPackageName()) || !contenu.getString("host").equals(HOTE)
                || numero <= Math.max(PROPRE, Math.max(memoire.getInt("numero", 0), memoire.getInt("refusee", 0)))) {
            return;
        }
        File rangement = rangement(ici);
        File neuf = new File(rangement, "en-cours");
        effacer(neuf);
        File avant = dossier(ici);
        String racine = neuf.getCanonicalPath() + File.separator;
        JSONArray fichiers = contenu.getJSONArray("files");
        long total = 0;
        for (int i = 0; i < fichiers.length(); i++) {
            JSONObject fichier = fichiers.getJSONObject(i);
            String chemin = fichier.getString("path");
            String empreinte = fichier.getString("sha256");
            int taille = fichier.getInt("size");
            total += taille;
            File la = new File(neuf, chemin);
            if (taille < 0 || total > TOTAL || !empreinte.matches("[0-9a-f]{64}") || !la.getCanonicalPath().startsWith(racine)) {
                throw new IOException("refusée : " + chemin);
            }
            // Ce qui n'a pas changé ne se télécharge pas.
            byte[] octets = garde(ici, avant, chemin);
            if (octets == null || !empreinte.equals(empreinte(octets))) {
                octets = lire(ADRESSE + "f/" + empreinte, taille);
            }
            if (!empreinte.equals(empreinte(octets))) {
                throw new GeneralSecurityException("abîmée : " + chemin);
            }
            File parent = la.getParentFile();
            if (parent == null || !parent.isDirectory() && !parent.mkdirs()) {
                throw new IOException("pas de place");
            }
            try (OutputStream sortie = new FileOutputStream(la)) {
                sortie.write(octets);
            }
        }
        File prete = new File(rangement, String.valueOf(numero));
        effacer(prete);
        if (!new File(neuf, "index.html").isFile() || !neuf.renameTo(prete)) {
            throw new IOException("incomplète");
        }
        memoire.edit().putInt("avant", avant == null ? 0 : memoire.getInt("numero", 0))
                .putInt("numero", numero).putString("hote", HOTE).putInt("essais", 0).commit();
        File[] tous = rangement.listFiles();
        for (File autre : tous == null ? new File[0] : tous) {
            if (!autre.equals(prete) && !autre.equals(avant)) {
                effacer(autre);
            }
        }
    }

    /** Le même fichier dans la version montrée, s'il y est. */
    private static byte[] garde(Context ici, File avant, String chemin) {
        try {
            return Ressources.tout(avant == null ? ici.getAssets().open("web/" + chemin) : new FileInputStream(new File(avant, chemin)));
        } catch (IOException absent) {
            return null;
        }
    }

    private static byte[] lire(String adresse, int plafond) throws IOException {
        HttpURLConnection lien = (HttpURLConnection) new URL(adresse).openConnection();
        lien.setConnectTimeout(15000);
        lien.setReadTimeout(30000);
        lien.setUseCaches(false);
        try {
            if (lien.getResponseCode() != 200) {
                throw new IOException(adresse + " : " + lien.getResponseCode());
            }
            ByteArrayOutputStream tout = new ByteArrayOutputStream();
            byte[] part = new byte[16384];
            try (InputStream entree = lien.getInputStream()) {
                for (int n = entree.read(part); n > 0; n = entree.read(part)) {
                    tout.write(part, 0, n);
                    if (tout.size() > plafond) {
                        throw new IOException("trop grand");
                    }
                }
            }
            return tout.toByteArray();
        } finally {
            lien.disconnect();
        }
    }

    private static String empreinte(byte[] octets) throws GeneralSecurityException {
        StringBuilder texte = new StringBuilder();
        for (byte b : MessageDigest.getInstance("SHA-256").digest(octets)) {
            texte.append(Character.forDigit(b >> 4 & 15, 16)).append(Character.forDigit(b & 15, 16));
        }
        return texte.toString();
    }

    private static byte[] octets(String chiffres) throws GeneralSecurityException {
        if (!chiffres.matches("([0-9a-f]{2}){1,400}")) {
            throw new GeneralSecurityException("signature illisible");
        }
        byte[] octets = new byte[chiffres.length() / 2];
        for (int i = 0; i < octets.length; i++) {
            octets[i] = (byte) Integer.parseInt(chiffres.substring(i * 2, i * 2 + 2), 16);
        }
        return octets;
    }

    private static void effacer(File quoi) {
        File[] dedans = quoi.listFiles();
        for (File f : dedans == null ? new File[0] : dedans) {
            effacer(f);
        }
        quoi.delete();
    }
}
