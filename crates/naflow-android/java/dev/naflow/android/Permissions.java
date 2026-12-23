package dev.naflow.android;

import android.app.Activity;

/**
 * Demande de permissions à l'exécution, lancée sur le thread UI. Appelée par Rust
 * (naflow-android, JNI) ; ne contient aucune règle métier.
 *
 * La réponse n'est pas reçue ici : NativeActivity ne transmet pas
 * onRequestPermissionsResult. Rust attend que la fenêtre du système se referme (l'activité
 * reprend le focus) puis relit l'état des permissions (ADR 0015).
 */
public final class Permissions {
    private Permissions() {}

    /** Affiche la demande du système pour ces permissions (« android.permission.CAMERA »…). */
    public static void demander(final Activity activite, final String[] permissions, final int code) {
        activite.runOnUiThread(new Runnable() {
            @Override
            public void run() {
                activite.requestPermissions(permissions, code);
            }
        });
    }
}
