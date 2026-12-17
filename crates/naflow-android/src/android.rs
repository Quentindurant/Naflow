//! JNI : contexte de l'application, presse-papiers, vibreur et liens ; fenêtre de l'activité
//! (écran allumé) par l'API sûre d'`android-activity`.

use std::fmt;
use std::sync::{PoisonError, RwLock};

use android_activity::{AndroidApp, WindowManagerFlags};

use jni::errors::Error as JniError;
use jni::objects::{JObject, JString, JValue};
use jni::refs::{Global, Reference};
use jni::sys::jobject;
use jni::{jni_sig, jni_str, Env, JavaVM};

/// Erreur d'un appel à Android.
#[derive(Debug)]
pub struct Error {
    message: String,
    java_exception: Option<String>,
}

impl Error {
    fn new(message: impl Into<String>) -> Self {
        Error { message: message.into(), java_exception: None }
    }

    /// Classe de l'exception Java levée, s'il y en a eu une
    /// (`"android.content.ActivityNotFoundException"`).
    pub fn java_exception(&self) -> Option<&str> {
        self.java_exception.as_deref()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<JniError> for Error {
    fn from(e: JniError) -> Self {
        match e {
            JniError::CaughtJavaException { name, msg, .. } => {
                let message = format!("{name} : {msg}");
                Error { message, java_exception: Some(name) }
            }
            other => Error::new(other.to_string()),
        }
    }
}

/// Appelle `f` avec l'`Application` Java, sur le thread courant (attaché à la JVM le temps
/// de l'appel). Une exception Java est attrapée et effacée : elle devient une [`Error`] qui
/// garde la classe de l'exception ([`Error::java_exception`]).
pub fn with_application<T>(f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, JniError>) -> Result<T, Error> {
    let context = ndk_context::android_context();
    if context.context().is_null() {
        return Err(Error::new("contexte Android absent (android-activity n'a pas démarré)"));
    }
    let raw = context.context() as jobject;
    let vm = JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> Result<T, Error> {
        env.with_local_frame(32, |env| -> Result<T, Error> {
            // SAFETY : `android-activity` publie dans `ndk_context` une référence **globale**
            // à l'`Application`, créée une fois par processus et jamais libérée (voir
            // `init_android_main_thread`) : elle reste valide pour toute la vie du processus.
            // Elle est seulement empruntée le temps de cet appel (aucun `Global` possédé ne
            // la libère), comme dans `naflow-web-android`.
            #[allow(unsafe_code)]
            let application = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let result = f(env, &application);
            if env.exception_check() {
                // Convertit l'exception en erreur Rust (classe, message) et l'efface.
                env.exception_catch()?;
            }
            result.map_err(Error::from)
        })
    })
}

/// Le service `ClipboardManager`.
fn clipboard_manager<'local>(env: &mut Env<'local>, context: &JObject<'_>) -> Result<JObject<'local>, JniError> {
    let name = env.new_string("clipboard")?;
    env.call_method(
        context,
        jni_str!("getSystemService"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}

/// Texte du presse-papiers : `None` s'il est vide ou ne contient pas de texte.
pub fn clipboard_get() -> Result<Option<String>, Error> {
    with_application(|env, context| {
        let manager = clipboard_manager(env, context)?;
        if manager.is_null() {
            return Ok(None);
        }
        let clip = env
            .call_method(&manager, jni_str!("getPrimaryClip"), jni_sig!("()Landroid/content/ClipData;"), &[])?
            .l()?;
        if clip.is_null() {
            return Ok(None);
        }
        let count = env.call_method(&clip, jni_str!("getItemCount"), jni_sig!("()I"), &[])?.i()?;
        if count < 1 {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                jni_str!("getItemAt"),
                jni_sig!("(I)Landroid/content/ClipData$Item;"),
                &[JValue::Int(0)],
            )?
            .l()?;
        // `coerceToText` : le texte de l'élément, ou celui d'une URI ou d'une intention.
        let text = env
            .call_method(
                &item,
                jni_str!("coerceToText"),
                jni_sig!("(Landroid/content/Context;)Ljava/lang/CharSequence;"),
                &[JValue::Object(context)],
            )?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let text = env.call_method(&text, jni_str!("toString"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        let text = env.cast_local::<JString>(text)?;
        let text = text.try_to_string(env)?;
        Ok((!text.is_empty()).then_some(text))
    })
}

/// Remplace le contenu du presse-papiers par `text` (texte brut).
pub fn clipboard_set(text: &str) -> Result<(), Error> {
    with_application(|env, context| {
        let manager = clipboard_manager(env, context)?;
        if manager.is_null() {
            return Err(JniError::NullPtr("ClipboardManager"));
        }
        let label = env.new_string("naflow")?;
        let value = env.new_string(text)?;
        let clip = env
            .call_static_method(
                jni_str!("android/content/ClipData"),
                jni_str!("newPlainText"),
                jni_sig!("(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"),
                &[JValue::Object(&label), JValue::Object(&value)],
            )?
            .l()?;
        env.call_method(
            &manager,
            jni_str!("setPrimaryClip"),
            jni_sig!("(Landroid/content/ClipData;)V"),
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    })
}

/// Le service `Vibrator` (`null` s'il n'existe pas).
fn vibrator<'local>(env: &mut Env<'local>, context: &JObject<'_>) -> Result<JObject<'local>, JniError> {
    let name = env.new_string("vibrator")?;
    env.call_method(
        context,
        jni_str!("getSystemService"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
        &[JValue::Object(&name)],
    )?
    .l()
}

/// `true` si l'appareil a un vibreur.
pub fn has_vibrator() -> Result<bool, Error> {
    with_application(|env, context| {
        let vibrator = vibrator(env, context)?;
        if vibrator.is_null() {
            return Ok(false);
        }
        env.call_method(&vibrator, jni_str!("hasVibrator"), jni_sig!("()Z"), &[])?.z()
    })
}

/// Fait vibrer selon un motif : `timings` en millisecondes (en commençant par une pause),
/// `amplitudes` de 0 à 255 pour chaque segment (`VibrationEffect.createWaveform`, API 26).
/// Sans vibreur, ne fait rien ; le motif est quand même vérifié par Android (un motif
/// invalide est une erreur partout). Demande la permission `VIBRATE` dans le manifeste.
pub fn vibrate(timings: &[i64], amplitudes: &[i32]) -> Result<(), Error> {
    if timings.len() != amplitudes.len() || timings.is_empty() {
        return Err(Error::new("motif de vibration invalide : durées et amplitudes de longueurs différentes"));
    }
    with_application(|env, context| {
        let java_timings = env.new_long_array(timings.len())?;
        java_timings.set_region(env, 0, timings)?;
        let java_amplitudes = env.new_int_array(amplitudes.len())?;
        java_amplitudes.set_region(env, 0, amplitudes)?;
        let effect = env
            .call_static_method(
                jni_str!("android/os/VibrationEffect"),
                jni_str!("createWaveform"),
                jni_sig!("([J[II)Landroid/os/VibrationEffect;"),
                &[JValue::Object(&java_timings), JValue::Object(&java_amplitudes), JValue::Int(-1)],
            )?
            .l()?;
        let vibrator = vibrator(env, context)?;
        if vibrator.is_null() || !env.call_method(&vibrator, jni_str!("hasVibrator"), jni_sig!("()Z"), &[])?.z()? {
            return Ok(());
        }
        env.call_method(
            &vibrator,
            jni_str!("vibrate"),
            jni_sig!("(Landroid/os/VibrationEffect;)V"),
            &[JValue::Object(&effect)],
        )?;
        Ok(())
    })
}

/// `Intent.FLAG_ACTIVITY_NEW_TASK` : obligatoire pour démarrer une activité depuis le
/// contexte de l'`Application` (et non d'une activité).
const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;

/// Ouvre `url` avec `Intent.ACTION_VIEW` dans l'app qui sait la traiter. Sans app capable,
/// l'erreur porte l'exception `android.content.ActivityNotFoundException`.
pub fn open_url(url: &str) -> Result<(), Error> {
    with_application(|env, context| {
        let text = env.new_string(url)?;
        let uri = env
            .call_static_method(
                jni_str!("android/net/Uri"),
                jni_str!("parse"),
                jni_sig!("(Ljava/lang/String;)Landroid/net/Uri;"),
                &[JValue::Object(&text)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            jni_str!("android/content/Intent"),
            jni_sig!("(Ljava/lang/String;Landroid/net/Uri;)V"),
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            &intent,
            jni_str!("addFlags"),
            jni_sig!("(I)Landroid/content/Intent;"),
            &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
        )?;
        env.call_method(
            context,
            jni_str!("startActivity"),
            jni_sig!("(Landroid/content/Intent;)V"),
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
}

/// L'activité en cours, confiée par la coque native au démarrage, et l'état voulu de
/// l'écran (à réappliquer si Android recrée l'activité).
static ACTIVITY: RwLock<Activity> = RwLock::new(Activity { app: None, keep_screen_on: false });

struct Activity {
    app: Option<AndroidApp>,
    keep_screen_on: bool,
}

fn apply_keep_screen_on(app: &AndroidApp, on: bool) {
    let flag = WindowManagerFlags::KEEP_SCREEN_ON;
    if on {
        app.set_window_flags(flag, WindowManagerFlags::empty());
    } else {
        app.set_window_flags(WindowManagerFlags::empty(), flag);
    }
}

/// Confie l'activité à cette crate (appelé par `naflow-shell` au démarrage de chaque
/// instance de l'activité). Réapplique l'écran allumé s'il avait été demandé.
pub fn set_activity(app: &AndroidApp) {
    let mut activity = ACTIVITY.write().unwrap_or_else(PoisonError::into_inner);
    if activity.keep_screen_on {
        apply_keep_screen_on(app, true);
    }
    activity.app = Some(app.clone());
}

/// Garde l'écran allumé (`FLAG_KEEP_SCREEN_ON` de la fenêtre) tant que l'app est au premier
/// plan, ou rend la main au système. Aucune permission n'est nécessaire.
pub fn keep_screen_on(on: bool) -> Result<(), Error> {
    let mut activity = ACTIVITY.write().unwrap_or_else(PoisonError::into_inner);
    let Some(app) = activity.app.clone() else {
        return Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)"));
    };
    apply_keep_screen_on(&app, on);
    activity.keep_screen_on = on;
    Ok(())
}
