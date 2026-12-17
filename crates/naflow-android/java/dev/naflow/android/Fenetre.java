package dev.naflow.android;

import android.app.Activity;
import android.view.WindowManager;

/**
 * Réglages de la fenêtre de l'activité, appliqués sur le thread UI : Android refuse qu'un
 * autre thread modifie une fenêtre affichée. Appelée par Rust (naflow-android, JNI) ; ne
 * contient aucune règle métier.
 */
public final class Fenetre {
    private Fenetre() {}

    /** Garde l'écran allumé (FLAG_KEEP_SCREEN_ON) ou rend la main au système. */
    public static void garderEcranAllume(final Activity activite, final boolean allume) {
        activite.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                if (allume) {
                    activite.getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                } else {
                    activite.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                }
            }
        });
    }
}
