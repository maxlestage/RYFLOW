package app.ryflow.hote;

import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.File;
import java.io.FileNotFoundException;

/** Prête à l'appareil photo le fichier où écrire, et rien d'autre. */
public final class Partage extends ContentProvider {
    static File dossier(Context ici) {
        File dossier = new File(ici.getCacheDir(), "photos");
        // Une photo lue ne sert plus : la suivante efface les autres.
        File[] avant = dossier.listFiles();
        if (avant != null) {
            for (File vieille : avant) {
                vieille.delete();
            }
        }
        dossier.mkdirs();
        return dossier;
    }

    static Uri adresse(Context ici, File photo) {
        return new Uri.Builder().scheme("content").authority(ici.getPackageName() + ".photos").appendPath(photo.getName()).build();
    }

    @Override
    public ParcelFileDescriptor openFile(Uri adresse, String mode) throws FileNotFoundException {
        String nom = adresse.getLastPathSegment();
        if (nom == null || !nom.matches("photo\\d+\\.jpg")) {
            throw new FileNotFoundException();
        }
        return ParcelFileDescriptor.open(new File(new File(getContext().getCacheDir(), "photos"), nom), ParcelFileDescriptor.parseMode(mode));
    }

    @Override
    public boolean onCreate() {
        return true;
    }

    @Override
    public String getType(Uri adresse) {
        return "image/jpeg";
    }

    @Override
    public Cursor query(Uri adresse, String[] colonnes, String ou, String[] valeurs, String ordre) {
        return null;
    }

    @Override
    public Uri insert(Uri adresse, ContentValues valeurs) {
        return null;
    }

    @Override
    public int delete(Uri adresse, String ou, String[] valeurs) {
        return 0;
    }

    @Override
    public int update(Uri adresse, ContentValues valeurs, String ou, String[] arguments) {
        return 0;
    }
}
