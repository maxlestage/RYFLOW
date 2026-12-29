package app.ryflow.hote;

import android.content.Context;
import android.content.SharedPreferences;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.util.Base64;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Arrays;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;

/** Les secrets de l'application, chiffrés par une clé que garde la puce de l'appareil et que personne ne lit. */
final class Coffre {
    private static final String CLE = "ryflow";
    private static final String FACON = "AES/GCM/NoPadding";
    private static final int VECTEUR = 12;

    private Coffre() {}

    private static SharedPreferences boites(Context ici) {
        return ici.getSharedPreferences("coffre", Context.MODE_PRIVATE);
    }

    private static SecretKey cle() throws GeneralSecurityException, java.io.IOException {
        KeyStore trousseau = KeyStore.getInstance("AndroidKeyStore");
        trousseau.load(null);
        if (trousseau.getKey(CLE, null) instanceof SecretKey gardee) {
            return gardee;
        }
        KeyGenerator fabrique = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        fabrique.init(new KeyGenParameterSpec.Builder(CLE, KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build());
        return fabrique.generateKey();
    }

    static void ranger(Context ici, String nom, String texte) throws GeneralSecurityException, java.io.IOException {
        Cipher serrure = Cipher.getInstance(FACON);
        serrure.init(Cipher.ENCRYPT_MODE, cle());
        byte[] ferme = serrure.doFinal(texte.getBytes(StandardCharsets.UTF_8));
        byte[] tout = Arrays.copyOf(serrure.getIV(), VECTEUR + ferme.length);
        System.arraycopy(ferme, 0, tout, VECTEUR, ferme.length);
        boites(ici).edit().putString(nom, Base64.encodeToString(tout, Base64.NO_WRAP)).apply();
    }

    /** Le secret de ce nom, ou `null`. */
    static String lire(Context ici, String nom) throws GeneralSecurityException, java.io.IOException {
        String garde = boites(ici).getString(nom, null);
        if (garde == null) {
            return null;
        }
        byte[] tout = Base64.decode(garde, Base64.NO_WRAP);
        Cipher serrure = Cipher.getInstance(FACON);
        serrure.init(Cipher.DECRYPT_MODE, cle(), new GCMParameterSpec(128, tout, 0, VECTEUR));
        return new String(serrure.doFinal(tout, VECTEUR, tout.length - VECTEUR), StandardCharsets.UTF_8);
    }

    static void jeter(Context ici, String nom) {
        boites(ici).edit().remove(nom).apply();
    }
}
