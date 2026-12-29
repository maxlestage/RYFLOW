package app.ryflow.hote;

import android.annotation.SuppressLint;
import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import java.util.Map;
import org.json.JSONException;
import org.json.JSONObject;

/** Les notifications, tout de suite ou plus tard : l'application peut être fermée, le téléphone redémarré. */
public final class Rappel extends BroadcastReceiver {
    private static final String CANAL = "application";

    static void prevoir(Context ici, JSONObject quoi) {
        long attente = Math.round(quoi.optDouble("after", 0) * 1000);
        if (attente <= 0) {
            montrer(ici, quoi);
            return;
        }
        try {
            quoi.put("quand", System.currentTimeMillis() + attente);
        } catch (JSONException impossible) {
            throw new IllegalStateException(impossible);
        }
        gardes(ici).edit().putString(quoi.optString("id"), quoi.toString()).apply();
        armer(ici, quoi);
    }

    static void oublier(Context ici, String id) {
        gardes(ici).edit().remove(id).apply();
        ici.getSystemService(AlarmManager.class).cancel(alarme(ici, id));
        ici.getSystemService(NotificationManager.class).cancel(id, 0);
    }

    private static SharedPreferences gardes(Context ici) {
        return ici.getSharedPreferences("rappels", Context.MODE_PRIVATE);
    }

    private static PendingIntent alarme(Context ici, String id) {
        Intent reveil = new Intent(ici, Rappel.class).setData(Uri.fromParts("rappel", id, null));
        return PendingIntent.getBroadcast(ici, 0, reveil, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private static void armer(Context ici, JSONObject quoi) {
        // Sans demander l'heure exacte : le système regroupe les réveils et épargne la batterie.
        ici.getSystemService(AlarmManager.class).setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, quoi.optLong("quand"), alarme(ici, quoi.optString("id")));
    }

    @Override
    public void onReceive(Context ici, Intent quoi) {
        if (Intent.ACTION_BOOT_COMPLETED.equals(quoi.getAction())) {
            for (Map.Entry<String, ?> garde : gardes(ici).getAll().entrySet()) {
                lire(garde.getValue(), rappel -> armer(ici, rappel));
            }
            return;
        }
        String id = quoi.getData() == null ? "" : quoi.getData().getSchemeSpecificPart();
        lire(gardes(ici).getString(id, null), rappel -> montrer(ici, rappel));
        gardes(ici).edit().remove(id).apply();
    }

    private interface Lecteur {
        void lire(JSONObject rappel);
    }

    private static void lire(Object texte, Lecteur lecteur) {
        if (texte == null) {
            return;
        }
        try {
            lecteur.lire(new JSONObject(texte.toString()));
        } catch (JSONException abime) {
            // Un rappel illisible n'est pas montré : il n'y a rien à dire.
            return;
        }
    }

    // Une application qui n'a pas demandé cette permission ne vient jamais ici : le pont refuse avant.
    @SuppressLint("NotificationPermission")
    private static void montrer(Context ici, JSONObject quoi) {
        NotificationManager tableau = ici.getSystemService(NotificationManager.class);
        tableau.createNotificationChannel(new NotificationChannel(CANAL, ici.getString(R.string.nom), NotificationManager.IMPORTANCE_DEFAULT));
        String id = quoi.optString("id");
        Intent ouvrir = new Intent(ici, Application.class)
                .setData(Uri.fromParts("rappel", id, null))
                .putExtra(Application.ECRAN, quoi.optString("to"))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_SINGLE_TOP);
        tableau.notify(id, 0, new Notification.Builder(ici, CANAL)
                .setSmallIcon(R.drawable.avis)
                .setContentTitle(quoi.optString("title"))
                .setContentText(quoi.optString("text"))
                .setStyle(new Notification.BigTextStyle().bigText(quoi.optString("text")))
                .setAutoCancel(true)
                .setContentIntent(PendingIntent.getActivity(ici, 0, ouvrir, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT))
                .build());
    }
}
