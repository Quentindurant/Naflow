// Coque web Android de Naflow : la seule partie écrite en Java.
//
// Compilée en dex par build.rs (javac + d8 du SDK Android, sans Gradle) et chargée en
// mémoire par la bibliothèque Rust (voir ADR 0011). Elle ne prend AUCUNE décision : chaque
// navigation est confiée à `decide`, implémentée en Rust (naflow_web::WebShell::decide).
package dev.naflow.web;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

public final class WebShell {
    // Codes renvoyés par `decide` ; doivent rester égaux à ceux de src/lib.rs (testé).
    // BLOCKED vaut 0 : si le code Rust échoue ou panique, JNI renvoie 0 et la navigation
    // est refusée (on échoue fermé).
    static final int BLOCKED = 0;
    static final int IN_APP = 1;
    static final int EXTERNAL = 2;

    private WebShell() {}

    /** Décision de navigation, implémentée en Rust et enregistrée par RegisterNatives. */
    private static native int decide(String url);

    /** Affiche `startUrl` dans une WebView plein écran (appelable depuis n'importe quel thread). */
    public static void start(final Activity activity, final String startUrl) {
        activity.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                show(activity, startUrl);
            }
        });
    }

    private static void show(Activity activity, String startUrl) {
        WebView view = new WebView(activity);
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        // Sûr par défaut : pas d'accès aux fichiers de l'app ni aux content providers,
        // pas de contenu http mélangé à une page https.
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
                return intercept(v.getContext(), request.getUrl().toString(), request.isForMainFrame());
            }
        });
        activity.setContentView(view);
        view.loadUrl(startUrl);
    }

    /** `true` : la WebView ne charge pas l'URL. */
    static boolean intercept(Context context, String url, boolean mainFrame) {
        int decision = decide(url);
        if (decision == IN_APP) {
            return false;
        }
        if (decision == EXTERNAL && mainFrame) {
            Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
            intent.addCategory(Intent.CATEGORY_BROWSABLE);
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            try {
                context.startActivity(intent);
            } catch (ActivityNotFoundException e) {
                // Aucune app ne sait ouvrir ce lien : on l'ignore.
            }
        }
        // Bloqué, ou lien externe demandé par un cadre (iframe) : rien n'est chargé.
        return true;
    }
}
