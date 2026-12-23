// Coque web Android de Naflow : la seule partie écrite en Java.
//
// Compilée en dex par build.rs (javac + d8 du SDK Android, sans Gradle) et chargée en
// mémoire par la bibliothèque Rust (voir ADR 0011). Elle ne prend AUCUNE décision de
// navigation : chaque URL est confiée à `decide`, implémentée en Rust
// (naflow_web::WebShell::decide).
//
// La WebView vit dans SA PROPRE FENÊTRE (un Dialog plein écran) : la fenêtre de la
// NativeActivity appartient au code natif (Window.takeSurface et takeInputQueue), une vue
// posée dedans ne serait ni dessinée ni touchable.
//
// Pont window.naflow (B-064b) : après chaque page du périmètre, la page reçoit un port de
// messages réservé à son origine (postWebMessage), et un petit script fourni par Rust. Chaque
// message est confié à `bridge`, implémentée en Rust (naflow_web_bridge::Bridge), avec
// l'URL de la page affichée : origine, taille, forme et liste blanche y sont vérifiées.
package dev.naflow.web;

import android.app.Activity;
import android.app.Dialog;
import android.content.ActivityNotFoundException;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.graphics.drawable.ColorDrawable;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.view.KeyEvent;
import android.view.ViewGroup;
import android.view.Window;
import android.webkit.ValueCallback;
import android.webkit.WebMessage;
import android.webkit.WebMessagePort;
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
    // Message qui accompagne le port du pont ; doit rester égal à PORT_MESSAGE en Rust (testé).
    static final String PORT_MESSAGE = "naflow:port";
    // Ajouté au user-agent de la WebView ; doit rester égal à USER_AGENT_MARK en Rust et dans
    // @naflow/bridge (testé).
    static final String USER_AGENT_MARK = " Naflow";

    // Accédés uniquement sur le thread UI. Une seule WebView à la fois, rattachée à
    // l'activité qui l'a demandée : Android peut créer une nouvelle instance de l'activité
    // dans le même processus (app rouverte après le bouton retour, relance depuis une autre
    // app) ; Rust rappelle alors `start`, et l'ancienne instance est fermée.
    private static Activity activity;
    private static Dialog dialog;
    private static WebView webView;
    // URL de départ, pour réafficher la coque dans une instance revenue au premier plan.
    private static String currentStartUrl;
    // Couleur de lancement (ARGB) et sa présence, réappliquées aux instances suivantes.
    private static int currentBackground;
    private static boolean hasBackground;
    // Script du pont window.naflow (fourni par Rust) et port de la page affichée.
    private static String bridgeScript;
    private static WebMessagePort bridgePort;
    // Numéro du port en cours : une réponse différée (permissions.request) n'est envoyée que
    // si la page qui l'a demandée est toujours là (même port).
    private static int bridgeGeneration;

    private WebShell() {}

    /** Décision de navigation, implémentée en Rust et enregistrée par RegisterNatives. */
    private static native int decide(String url);

    /**
     * Message du pont envoyé par la page `pageUrl` (port `generation`) ; réponse JSON, ou null
     * si elle viendra plus tard par `repondre` (Rust, RegisterNatives).
     */
    private static native String bridge(String pageUrl, String message, int generation);

    /** Affiche `startUrl` dans une WebView plein écran (appelable depuis n'importe quel thread). */
    public static void start(final Activity owner, final String startUrl, final int background, final boolean withBackground, final String script) {
        owner.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                bridgeScript = script;
                currentStartUrl = startUrl;
                currentBackground = background;
                hasBackground = withBackground;
                show(owner, startUrl);
            }
        });
    }

    /**
     * Cycle de vie de l'activité `owner`, transmis par Rust (appelables depuis n'importe quel
     * thread). Sans effet si `owner` n'est plus l'activité qui porte la WebView : la
     * destruction d'une ancienne instance ne doit pas fermer la nouvelle.
     */
    public static void pause(final Activity owner) {
        owner.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (activity == owner && webView != null) {
                    webView.onPause();
                }
            }
        });
    }

    public static void resume(final Activity owner) {
        owner.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (activity == owner && webView != null) {
                    webView.onResume();
                } else if (currentStartUrl != null) {
                    // Instance revenue au premier plan sans WebView (une instance plus récente
                    // la lui avait prise, puis a été fermée) : on la lui rend.
                    show(owner, currentStartUrl);
                }
            }
        });
    }

    public static void destroy(final Activity owner) {
        owner.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (activity == owner) {
                    close();
                }
            }
        });
    }

    /** Ferme la fenêtre et libère la WebView de l'activité courante. Thread UI. */
    private static void close() {
        if (bridgePort != null) {
            bridgePort.close();
            bridgePort = null;
        }
        if (dialog != null) {
            dialog.dismiss();
            dialog = null;
        }
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        activity = null;
    }

    private static void show(final Activity owner, String startUrl) {
        if (activity == owner && webView != null) {
            return;
        }
        // Nouvelle instance de l'activité : la WebView de l'ancienne est fermée.
        close();
        WebView view = new WebView(owner);
        if (hasBackground) {
            // Écran de lancement : la WebView est peinte de cette couleur avant le premier
            // rendu de la page (et derrière une page sans fond), pas de flash blanc.
            view.setBackgroundColor(currentBackground);
        }
        WebSettings settings = view.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        // Sûr par défaut : pas d'accès aux fichiers de l'app ni aux content providers,
        // pas de contenu http mélangé à une page https.
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        // Repère « Naflow » dans le user-agent : le site sait qu'il est dans l'app dès le
        // chargement, avant l'injection du pont (@naflow/bridge, isNaflow()).
        settings.setUserAgentString(settings.getUserAgentString() + USER_AGENT_MARK);
        view.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest request) {
                return intercept(v.getContext(), request.getUrl().toString(), request.isForMainFrame());
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                connectBridge(v, url);
            }
        });

        // Thème plein écran (non flottant) : la fenêtre couvre tout l'écran, barre d'état gardée.
        Dialog window = new Dialog(owner, android.R.style.Theme_DeviceDefault_Light_NoActionBar);
        window.setCancelable(false);
        window.setOnKeyListener(new DialogInterface.OnKeyListener() {
            @Override
            public boolean onKey(DialogInterface d, int keyCode, KeyEvent event) {
                if (keyCode != KeyEvent.KEYCODE_BACK) {
                    return false;
                }
                if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) {
                    back();
                }
                return true;
            }
        });
        window.setContentView(view, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        Window w = window.getWindow();
        if (w != null && hasBackground) {
            w.setBackgroundDrawable(new ColorDrawable(currentBackground));
        }
        window.show();
        if (w != null) {
            w.setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        }

        activity = owner;
        dialog = window;
        webView = view;
        view.requestFocus();
        view.loadUrl(startUrl);
    }

    /**
     * Branche le pont sur la page `url` qui vient de se charger (thread UI) : script injecté
     * dans le cadre principal, puis port de messages envoyé à la page, réservé à son origine.
     * Une page hors du périmètre ne reçoit rien.
     */
    static void connectBridge(final WebView v, String url) {
        if (v != webView || bridgeScript == null || url == null || decide(url) != IN_APP) {
            return;
        }
        Uri page = Uri.parse(url);
        String scheme = page.getScheme();
        if (!("https".equals(scheme) || "http".equals(scheme)) || page.getHost() == null) {
            return;
        }
        final Uri origin = Uri.parse(scheme + "://" + page.getHost() + (page.getPort() == -1 ? "" : ":" + page.getPort()));
        if (bridgePort != null) {
            bridgePort.close();
        }
        final WebMessagePort[] ports = v.createWebMessageChannel();
        bridgePort = ports[0];
        final int generation = ++bridgeGeneration;
        ports[0].setWebMessageCallback(new WebMessagePort.WebMessageCallback() {
            @Override
            public void onMessage(WebMessagePort port, WebMessage message) {
                // Thread UI : l'URL lue est celle de la page affichée à cet instant.
                String current = webView != null ? webView.getUrl() : null;
                String data = message.getData();
                String reply = bridge(current != null ? current : "", data != null ? data : "", generation);
                if (reply != null) {
                    port.postMessage(new WebMessage(reply));
                }
            }
        }, new Handler(Looper.getMainLooper()));
        v.evaluateJavascript(bridgeScript, new PortSender(v, ports[1], origin));
    }

    /**
     * La fenêtre de la WebView a-t-elle le focus ? Lu par naflow-android (n'importe quel
     * thread) pour voir la fin d'une demande de permission : la fenêtre de l'activité, elle,
     * n'a jamais le focus (ADR 0015).
     */
    static boolean aLeFocus() {
        Dialog d = dialog;
        return d != null && d.getWindow() != null && d.getWindow().getDecorView().hasWindowFocus();
    }

    /**
     * Réponse différée du pont (appelée par Rust, depuis n'importe quel thread) : envoyée sur
     * le thread UI, au port `generation` s'il est toujours celui de la page affichée.
     */
    static void repondre(final int generation, final String reply) {
        new Handler(Looper.getMainLooper()).post(new Runnable() {
            @Override
            public void run() {
                if (generation == bridgeGeneration && bridgePort != null) {
                    bridgePort.postMessage(new WebMessage(reply));
                }
            }
        });
    }

    /**
     * Une fois le script en place, envoie le port à la page (et à elle seule : son origine).
     * Type brut (`ValueCallback` sans `<String>`) : d8 8.2 plante (NullPointerException
     * interne) sur une classe compilée par javac 21 qui implémente une interface générique.
     */
    @SuppressWarnings("rawtypes")
    private static final class PortSender implements ValueCallback {
        private final WebView view;
        private final WebMessagePort port;
        private final Uri origin;

        PortSender(WebView view, WebMessagePort port, Uri origin) {
            this.view = view;
            this.port = port;
            this.origin = origin;
        }

        @Override
        public void onReceiveValue(Object ignored) {
            if (view == webView) {
                view.postWebMessage(new WebMessage(PORT_MESSAGE, new WebMessagePort[] { port }), origin);
            }
        }
    }

    /** Bouton retour : page précédente du site, sinon fermeture de l'app. */
    static void back() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else if (activity != null) {
            activity.finish();
        }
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
