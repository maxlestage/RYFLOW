package app.ryflow.hote;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.provider.MediaStore;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.GeolocationPermissions;
import android.webkit.JavascriptInterface;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * L'hôte natif d'une application RYFLOW : il montre son interface, prise dans l'application
 * elle-même, et répond à ce qu'elle demande à l'appareil. Rien n'est lu sur le réseau
 * que ce que project.ryflow déclare.
 */
public final class Application extends Activity {
    /** Un domaine que Google réserve aux fichiers d'une application : personne d'autre n'y répond. */
    static final String ORIGINE = "https://appassets.androidplatform.net";
    static final String ECRAN = "ecran";
    private static final int IMAGE = 1;

    /** Ce qui attend la réponse de la personne à une demande de permission. */
    private interface Suite {
        void dire(boolean oui);
    }

    private final Map<Integer, Suite> attentes = new HashMap<>();
    private int numero = 100;
    private FrameLayout cadre;
    private WebView page;
    private ValueCallback<Uri[]> choix;
    private File prise;

    @Override
    protected void onCreate(Bundle avant) {
        super.onCreate(avant);
        cadre = new FrameLayout(this);
        cadre.setBackgroundColor(getColor(R.color.fond));
        cadre.setOnApplyWindowInsetsListener((vue, bords) -> {
            // Ni les barres du système, ni l'encoche, ni le clavier ne couvrent l'application.
            if (Build.VERSION.SDK_INT >= 30) {
                Insets b = bords.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                vue.setPadding(b.left, b.top, b.right, b.bottom);
                return WindowInsets.CONSUMED;
            }
            vue.setPadding(bords.getSystemWindowInsetLeft(), bords.getSystemWindowInsetTop(), bords.getSystemWindowInsetRight(), bords.getSystemWindowInsetBottom());
            return bords.consumeSystemWindowInsets();
        });
        setContentView(cadre);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::revenir);
        }
        ouvrir(avant);
    }

    private void ouvrir(Bundle avant) {
        page = new WebView(this);
        page.setBackgroundColor(0);
        page.setOverScrollMode(View.OVER_SCROLL_NEVER);
        WebSettings reglages = page.getSettings();
        reglages.setJavaScriptEnabled(true);
        reglages.setDomStorageEnabled(true);
        reglages.setAllowFileAccess(false);
        reglages.setAllowContentAccess(false);
        reglages.setGeolocationEnabled({{location}});
        reglages.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        reglages.setTextZoom(Math.round(100 * getResources().getConfiguration().fontScale));
        WebView.setWebContentsDebuggingEnabled((getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0);
        page.addJavascriptInterface(new Pont(), "RyflowAndroid");
        page.setWebViewClient(new Fichiers());
        page.setWebChromeClient(new Demandes());
        cadre.addView(page);
        if (avant == null || page.restoreState(avant) == null) {
            page.loadUrl(ORIGINE + "/index.html" + ecran(getIntent()));
        }
    }

    /** L'écran que demande un lien ou une notification, comme `#/tache/3`, ou rien. */
    private static String ecran(Intent demande) {
        String ecran = demande == null ? null : demande.getStringExtra(ECRAN);
        Uri lien = demande == null ? null : demande.getData();
        if (ecran == null && lien != null) {
            ecran = lien.getFragment() != null
                    ? "#" + lien.getFragment()
                    : lien.getScheme() != null && lien.getScheme().startsWith("http")
                            ? ""
                            : "#" + (lien.getHost() == null || lien.getHost().isEmpty() ? "" : "/" + lien.getHost()) + (lien.getPath() == null ? "" : lien.getPath());
        }
        return ecran != null && ecran.startsWith("#/") ? "#" + Uri.encode(Uri.decode(ecran.substring(1)), "/") : "";
    }

    @Override
    protected void onNewIntent(Intent demande) {
        super.onNewIntent(demande);
        setIntent(demande);
        String ecran = ecran(demande);
        if (!ecran.isEmpty()) {
            page.evaluateJavascript("location.hash=" + JSONObject.quote(ecran.substring(1)), null);
        }
    }

    // --- Le cycle de vie -------------------------------------------------------

    private boolean partie;

    @Override
    protected void onSaveInstanceState(Bundle etat) {
        super.onSaveInstanceState(etat);
        page.saveState(etat);
    }

    @Override
    protected void onPause() {
        page.onPause();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        page.onResume();
        if (partie) {
            partie = false;
            page.evaluateJavascript("dispatchEvent(new Event('ryflow-reprise'))", null);
        }
    }

    /** La personne s'en va, même si elle revient avant que l'écran soit arrêté. */
    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        partie = true;
    }

    @Override
    protected void onStop() {
        super.onStop();
        partie = true;
    }

    @Override
    protected void onDestroy() {
        cadre.removeAllViews();
        page.destroy();
        super.onDestroy();
    }

    @Override
    public void onConfigurationChanged(Configuration neuve) {
        super.onConfigurationChanged(neuve);
        cadre.setBackgroundColor(getColor(R.color.fond));
        page.getSettings().setTextZoom(Math.round(100 * neuve.fontScale));
    }

    /** Le geste ou le bouton Retour : l'écran d'avant, puis la sortie. */
    private void revenir() {
        if (page.canGoBack()) {
            page.goBack();
        } else {
            finish();
        }
    }

    /** Avant Android 13 seulement : ensuite, `getOnBackInvokedDispatcher` appelle `revenir`. */
    @Override
    @SuppressLint("GestureBackNavigation")
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        revenir();
    }

    // --- Les fichiers de l'application -----------------------------------------

    private final class Fichiers extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView vue, WebResourceRequest demande) {
            Uri adresse = demande.getUrl();
            return adresse.toString().startsWith(ORIGINE + "/") ? Ressources.lire(getAssets(), adresse.getPath(), demande.getRequestHeaders().get("Range")) : null;
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView vue, WebResourceRequest demande) {
            Uri adresse = demande.getUrl();
            if (adresse.toString().startsWith(ORIGINE + "/")) {
                return false;
            }
            // Un site s'ouvre dans le navigateur, jamais à la place de l'application.
            if (Arrays.asList("https", "mailto", "tel").contains(adresse.getScheme())) {
                try {
                    startActivity(new Intent(Intent.ACTION_VIEW, adresse));
                } catch (android.content.ActivityNotFoundException personne) {
                    return true;
                }
            }
            return true;
        }

        @Override
        public boolean onRenderProcessGone(WebView vue, RenderProcessGoneDetail pourquoi) {
            // Le système a repris la mémoire de la page : elle se rouvre, avec ce qu'elle garde.
            cadre.removeAllViews();
            vue.destroy();
            ouvrir(null);
            return true;
        }
    }

    // --- Les permissions ---------------------------------------------------------

    private boolean permis(String nom) {
        return checkSelfPermission(nom) == PackageManager.PERMISSION_GRANTED;
    }

    /** Une permission, et celles qui se demandent avec elle. */
    private void demander(Suite suite, String nom, String... avec) {
        if (permis(nom)) {
            suite.dire(true);
            return;
        }
        getPreferences(MODE_PRIVATE).edit().putBoolean(nom, true).apply();
        attentes.put(++numero, suite);
        List<String> noms = new ArrayList<>(List.of(avec));
        noms.add(0, nom);
        requestPermissions(noms.toArray(new String[0]), numero);
    }

    /** « yes », « ask » si la personne n'a pas encore répondu, « no » sinon. */
    private String droit(String nom) {
        if (permis(nom)) {
            return "yes";
        }
        return shouldShowRequestPermissionRationale(nom) || !getPreferences(MODE_PRIVATE).getBoolean(nom, false) ? "ask" : "no";
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] noms, int[] reponses) {
        super.onRequestPermissionsResult(code, noms, reponses);
        Suite suite = attentes.remove(code);
        if (suite != null) {
            // La position approchée suffit à dire oui.
            suite.dire(Arrays.stream(reponses).anyMatch(r -> r == PackageManager.PERMISSION_GRANTED));
        }
    }

    private final class Demandes extends WebChromeClient {
        @Override
        public void onGeolocationPermissionsShowPrompt(String origine, GeolocationPermissions.Callback reponse) {
            if (!origine.startsWith(ORIGINE)) {
                reponse.invoke(origine, false, false);
                return;
            }
            demander(oui -> reponse.invoke(origine, oui, false), Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION);
        }

        @Override
        public void onPermissionRequest(PermissionRequest demande) {
            boolean son = demande.getOrigin().toString().startsWith(ORIGINE) && Arrays.equals(demande.getResources(), new String[] {PermissionRequest.RESOURCE_AUDIO_CAPTURE});
            if (!son) {
                demande.deny();
                return;
            }
            demander(oui -> {
                if (oui) {
                    demande.grant(demande.getResources());
                } else {
                    demande.deny();
                }
            }, Manifest.permission.RECORD_AUDIO);
        }

        /** Une image : l'appareil photo, ou une de celles de la personne. */
        @Override
        public boolean onShowFileChooser(WebView vue, ValueCallback<Uri[]> reponse, FileChooserParams quoi) {
            if (choix != null) {
                choix.onReceiveValue(null);
            }
            choix = reponse;
            Intent chercher = new Intent(Intent.ACTION_GET_CONTENT).setType("image/*").addCategory(Intent.CATEGORY_OPENABLE);
            Intent menu = Intent.createChooser(chercher, null);
            if ({{camera}}) {
                try {
                    prise = File.createTempFile("photo", ".jpg", Partage.dossier(Application.this));
                    Uri ou = Partage.adresse(Application.this, prise);
                    Intent photo = new Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, ou).addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
                    photo.setClipData(ClipData.newRawUri("", ou));
                    menu.putExtra(Intent.EXTRA_INITIAL_INTENTS, new Intent[] {photo});
                } catch (IOException plein) {
                    prise = null;
                }
            }
            startActivityForResult(menu, IMAGE);
            return true;
        }
    }

    @Override
    protected void onActivityResult(int code, int resultat, Intent donnees) {
        super.onActivityResult(code, resultat, donnees);
        if (code != IMAGE || choix == null) {
            return;
        }
        Uri image = resultat != RESULT_OK ? null : donnees != null && donnees.getData() != null ? donnees.getData() : prise != null && prise.length() > 0 ? Partage.adresse(this, prise) : null;
        choix.onReceiveValue(image == null ? null : new Uri[] {image});
        choix = null;
    }

    // --- Ce que l'interface demande à l'appareil ---------------------------------

    private final class Pont {
        /** `quoi` et son contenu en JSON ; la réponse revient par `ryflowRepond`. */
        @JavascriptInterface
        public void demande(String numero, String quoi, String contenu) {
            runOnUiThread(() -> {
                try {
                    traiter(numero, quoi, new JSONObject(contenu));
                } catch (JSONException | RuntimeException faux) {
                    refuser(numero, "unavailable");
                }
            });
        }
    }

    private void repondre(String numero, Object valeur) {
        rendre(numero, "ok", valeur);
    }

    private void refuser(String numero, String raison) {
        rendre(numero, "error", raison);
    }

    private void rendre(String numero, String nom, Object valeur) {
        try {
            String texte = new JSONObject().put(nom, valeur).toString();
            page.evaluateJavascript("ryflowRepond(" + JSONObject.quote(numero) + "," + JSONObject.quote(texte) + ")", null);
        } catch (JSONException impossible) {
            throw new IllegalStateException(impossible);
        }
    }

    private void traiter(String numero, String quoi, JSONObject contenu) throws JSONException {
        switch (quoi) {
            case "sait" -> repondre(numero, new JSONArray(List.of("share", "copy", "haptic", "notify", "forget", "locate", "can")));
            case "copy" -> {
                getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText(getString(R.string.nom), contenu.getString("text")));
                repondre(numero, true);
            }
            case "share" -> partager(numero, contenu);
            case "haptic" -> vibrer(numero, contenu.getString("style"));
            case "notify" -> {
                if (!{{notifications}}) {
                    refuser(numero, "refused");
                } else if (Build.VERSION.SDK_INT >= 33) {
                    demander(oui -> {
                        if (oui) {
                            Rappel.prevoir(this, contenu);
                            repondre(numero, true);
                        } else {
                            refuser(numero, "refused");
                        }
                    }, Manifest.permission.POST_NOTIFICATIONS);
                } else {
                    Rappel.prevoir(this, contenu);
                    repondre(numero, true);
                }
            }
            case "locate" -> {
                if (!{{location}}) {
                    refuser(numero, "refused");
                } else {
                    demander(oui -> {
                        if (oui) {
                            new Position(numero).chercher();
                        } else {
                            refuser(numero, "refused");
                        }
                    }, Manifest.permission.ACCESS_COARSE_LOCATION, Manifest.permission.ACCESS_FINE_LOCATION);
                }
            }
            case "forget" -> {
                Rappel.oublier(this, contenu.getString("id"));
                repondre(numero, true);
            }
            case "can" -> repondre(numero, capacites());
            case "serveur" -> new Thread(() -> interroger(numero, contenu)).start();
            default -> refuser(numero, "unavailable");
        }
    }

    /** Une position, demandée à tout ce qui sait la donner, le réseau comme le GPS : la première réponse compte. */
    private final class Position implements LocationListener {
        private static final long PATIENCE = 20000;
        private final String numero;
        private final LocationManager lieux = getSystemService(LocationManager.class);
        private final Handler horloge = new Handler(Looper.getMainLooper());
        private boolean finie;

        Position(String numero) {
            this.numero = numero;
        }

        @SuppressLint("MissingPermission")
        void chercher() {
            boolean demandee = false;
            for (String source : lieux.getProviders(true)) {
                if (source.equals(LocationManager.PASSIVE_PROVIDER)) {
                    continue;
                }
                try {
                    lieux.requestLocationUpdates(source, 0, 0, this, Looper.getMainLooper());
                    demandee = true;
                } catch (SecurityException reserve) {
                    // Le GPS est réservé à une position précise, que la personne peut refuser.
                    continue;
                }
            }
            if (demandee) {
                horloge.postDelayed(() -> finir(derniere()), PATIENCE);
            } else {
                finir(derniere());
            }
        }

        /** Celle que l'appareil connaît déjà, si elle a moins de dix minutes. */
        @SuppressLint("MissingPermission")
        private Location derniere() {
            Location mieux = null;
            for (String source : lieux.getProviders(true)) {
                try {
                    Location connue = lieux.getLastKnownLocation(source);
                    if (connue != null && System.currentTimeMillis() - connue.getTime() < 600000 && (mieux == null || connue.getTime() > mieux.getTime())) {
                        mieux = connue;
                    }
                } catch (SecurityException reserve) {
                    continue;
                }
            }
            return mieux;
        }

        private void finir(Location ou) {
            if (finie) {
                return;
            }
            finie = true;
            horloge.removeCallbacksAndMessages(null);
            lieux.removeUpdates(this);
            try {
                if (ou == null) {
                    refuser(numero, lieux.getProviders(true).size() > 1 ? "timeout" : "unavailable");
                } else {
                    repondre(numero, new JSONObject().put("latitude", ou.getLatitude()).put("longitude", ou.getLongitude()).put("accuracy", ou.getAccuracy()));
                }
            } catch (JSONException impossible) {
                refuser(numero, "unavailable");
            }
        }

        @Override
        public void onLocationChanged(Location ou) {
            finir(ou);
        }

        // Avant Android 11, ces trois-là n'existent pas d'office.
        @Override
        public void onProviderEnabled(String source) {}

        @Override
        public void onProviderDisabled(String source) {}

        @Override
        @SuppressWarnings("deprecation")
        public void onStatusChanged(String source, int etat, Bundle plus) {}
    }

    /** Une demande au serveur de l'application, à l'adresse de project.ryflow. */
    private void interroger(String numero, JSONObject demande) {
        try {
            String chemin = demande.getString("path");
            if (getString(R.string.site).isEmpty() || !chemin.startsWith("/") || chemin.startsWith("//")) {
                throw new IOException();
            }
            HttpURLConnection lien = (HttpURLConnection) new URL(getString(R.string.site) + chemin.substring(1)).openConnection();
            lien.setConnectTimeout(20000);
            lien.setReadTimeout(20000);
            lien.setInstanceFollowRedirects(false);
            String methode = demande.getString("method").toUpperCase(java.util.Locale.ROOT);
            lien.setRequestMethod(methode);
            lien.setRequestProperty("Accept", "application/json");
            byte[] corps = demande.optString("body").getBytes(StandardCharsets.UTF_8);
            if (corps.length > 0) {
                lien.setDoOutput(true);
                lien.setRequestProperty("Content-Type", "application/json");
                try (OutputStream sortie = lien.getOutputStream()) {
                    sortie.write(corps);
                }
            }
            int code = lien.getResponseCode();
            InputStream contenu = code < 400 ? lien.getInputStream() : lien.getErrorStream();
            String texte = contenu == null ? "" : new String(Ressources.tout(contenu), StandardCharsets.UTF_8);
            JSONObject rendu = new JSONObject().put("status", code).put("body", texte);
            runOnUiThread(() -> repondre(numero, rendu));
        } catch (IOException | JSONException panne) {
            runOnUiThread(() -> refuser(numero, "network"));
        }
    }

    private void partager(String numero, JSONObject quoi) {
        List<String> texte = new ArrayList<>();
        if (!quoi.optString("text").isEmpty()) {
            texte.add(quoi.optString("text"));
        }
        String adresse = quoi.optString("url");
        // L'adresse d'un écran n'a de sens pour d'autres que si l'application est aussi sur le Web.
        if (adresse.startsWith("https://") || !adresse.isEmpty() && !getString(R.string.site).isEmpty()) {
            texte.add(adresse.startsWith("https://") ? adresse : getString(R.string.site) + adresse);
        }
        Intent envoi = new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, String.join("\n", texte));
        if (!quoi.optString("title").isEmpty()) {
            envoi.putExtra(Intent.EXTRA_SUBJECT, quoi.optString("title")).putExtra(Intent.EXTRA_TITLE, quoi.optString("title"));
        }
        startActivity(Intent.createChooser(envoi, null));
        repondre(numero, true);
    }

    private void vibrer(String numero, String genre) {
        Vibrator moteur = getSystemService(Vibrator.class);
        if (moteur == null || !moteur.hasVibrator()) {
            refuser(numero, "unavailable");
            return;
        }
        moteur.vibrate(switch (genre) {
            case "medium" -> VibrationEffect.createOneShot(20, 160);
            case "heavy" -> VibrationEffect.createOneShot(35, 255);
            case "success" -> VibrationEffect.createWaveform(new long[] {0, 12, 60, 24}, -1);
            case "warning" -> VibrationEffect.createWaveform(new long[] {0, 24, 80, 24}, -1);
            case "error" -> VibrationEffect.createWaveform(new long[] {0, 30, 50, 30, 50, 30}, -1);
            default -> VibrationEffect.createOneShot(10, 90);
        });
        repondre(numero, true);
    }

    private JSONObject capacites() throws JSONException {
        Vibrator moteur = getSystemService(Vibrator.class);
        android.net.ConnectivityManager reseau = getSystemService(android.net.ConnectivityManager.class);
        return new JSONObject()
                .put("share", "yes")
                .put("copy", "yes")
                .put("photo", "yes")
                .put("haptic", moteur != null && moteur.hasVibrator() ? "yes" : "no")
                .put("locate", {{location}} ? droit(Manifest.permission.ACCESS_COARSE_LOCATION) : "no")
                .put("notify", !{{notifications}} ? "no" : Build.VERSION.SDK_INT >= 33 ? droit(Manifest.permission.POST_NOTIFICATIONS) : "yes")
                .put("record", {{microphone}} ? droit(Manifest.permission.RECORD_AUDIO) : "no")
                .put("online", reseau.getActiveNetwork() == null ? "no" : "yes");
    }
}
