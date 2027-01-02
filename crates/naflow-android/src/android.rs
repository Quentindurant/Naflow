//! JNI : contexte de l'application, presse-papiers, vibreur et liens ; fenêtre de l'activité
//! (écran allumé) par une petite classe Java compilée en dex (`java/`, ADR 0011).

use std::fmt;
use std::sync::{OnceLock, PoisonError, RwLock};

use android_activity::AndroidApp;

use jni::errors::Error as JniError;
use jni::objects::{JClass, JObject, JString, JValue};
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

/// Classes Java de `java/`, compilées en dex par `build.rs` (vide si les outils manquaient).
static DEX: &[u8] = include_bytes!(env!("NAFLOW_ANDROID_DEX"));
/// Pourquoi le dex est vide, le cas échéant.
const DEX_ERROR: &str = include_str!(env!("NAFLOW_ANDROID_DEX_ERREUR"));
/// Le chargeur des classes du dex, créé une fois par processus.
static DEX_LOADER: OnceLock<Global<JObject<'static>>> = OnceLock::new();
/// La classe `dev.naflow.android.Fenetre`, chargée une fois par processus.
static FENETRE: OnceLock<Global<JClass<'static>>> = OnceLock::new();
/// La classe `dev.naflow.android.Permissions`, chargée une fois par processus.
static PERMISSIONS: OnceLock<Global<JClass<'static>>> = OnceLock::new();

/// L'activité en cours, confiée par la coque native au démarrage, et l'état voulu de
/// l'écran (réappliqué si Android recrée l'activité dans le même processus).
static ACTIVITY: RwLock<Activity> = RwLock::new(Activity { app: None, keep_screen_on: false });

struct Activity {
    app: Option<AndroidApp>,
    keep_screen_on: bool,
}

/// Confie l'activité à cette crate (appelé par `naflow-shell` au démarrage de chaque
/// instance de l'activité). Réapplique l'écran allumé s'il avait été demandé.
pub fn set_activity(app: &AndroidApp) {
    let keep_screen_on = {
        let mut activity = ACTIVITY.write().unwrap_or_else(PoisonError::into_inner);
        activity.app = Some(app.clone());
        activity.keep_screen_on
    };
    if keep_screen_on {
        if let Err(e) = apply_keep_screen_on(app, true) {
            log::error!("écran allumé : {e}");
        }
    }
}

/// Appelle `f` avec l'activité Java de `app`, sur le thread courant (attaché à la JVM le
/// temps de l'appel). Une exception Java devient une [`Error`], comme pour
/// [`with_application`].
fn with_activity<T>(
    app: &AndroidApp,
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, JniError>,
) -> Result<T, Error> {
    let raw = app.activity_as_ptr() as jobject;
    if raw.is_null() {
        return Err(Error::new("activité Android absente"));
    }
    let vm = JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> Result<T, Error> {
        env.with_local_frame(32, |env| -> Result<T, Error> {
            // SAFETY : `activity_as_ptr` renvoie une référence **globale** JNI à l'activité,
            // valide tant que `app` existe (doc d'`android-activity`) ; `app` est un clone
            // gardé dans `ACTIVITY` pendant tout l'appel. La référence est seulement
            // empruntée (aucun `Global` possédé ne la libère), exactement comme dans
            // `naflow-web-android` (ADR 0011, amendement du 2026-12-17).
            #[allow(unsafe_code)]
            let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
            let result = f(env, &activity);
            if env.exception_check() {
                env.exception_catch()?;
            }
            result.map_err(Error::from)
        })
    })
}

/// Le chargeur des classes Java du dex embarqué (créé une fois par processus), avec le
/// chargeur de classes de l'app comme parent.
fn dex_loader(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<&'static Global<JObject<'static>>, JniError> {
    if let Some(loader) = DEX_LOADER.get() {
        return Ok(loader);
    }
    let bytes = env.byte_array_from_slice(DEX)?;
    let buffer = env
        .call_static_method(
            jni_str!("java/nio/ByteBuffer"),
            jni_str!("wrap"),
            jni_sig!("([B)Ljava/nio/ByteBuffer;"),
            &[JValue::Object(&bytes)],
        )?
        .l()?;
    let parent =
        env.call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
    let loader = env.new_object(
        jni_str!("dalvik/system/InMemoryDexClassLoader"),
        jni_sig!("(Ljava/nio/ByteBuffer;Ljava/lang/ClassLoader;)V"),
        &[JValue::Object(&buffer), JValue::Object(&parent)],
    )?;
    let global = env.new_global_ref(&loader)?;
    let _ = DEX_LOADER.set(global);
    DEX_LOADER.get().ok_or(JniError::NullPtr("chargeur du dex"))
}

/// Une classe du dex embarqué (`"dev.naflow.android.Fenetre"`), chargée une fois et gardée
/// dans `cache`.
fn dex_class(
    env: &mut Env<'_>,
    activity: &JObject<'_>,
    cache: &'static OnceLock<Global<JClass<'static>>>,
    name: &str,
) -> Result<&'static Global<JClass<'static>>, JniError> {
    if let Some(class) = cache.get() {
        return Ok(class);
    }
    let loader = dex_loader(env, activity)?;
    let name = env.new_string(name)?;
    let class = env
        .call_method(
            loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    let class = env.cast_local::<JClass>(class)?;
    let global = env.new_global_ref(&class)?;
    let _ = cache.set(global);
    cache.get().ok_or(JniError::NullPtr("classe du dex"))
}

fn dex_missing() -> Option<Error> {
    DEX.is_empty().then(|| Error::new(format!("classes Java absentes de l'app : {DEX_ERROR}")))
}

fn apply_keep_screen_on(app: &AndroidApp, on: bool) -> Result<(), Error> {
    if let Some(e) = dex_missing() {
        return Err(e);
    }
    with_activity(app, |env, activity| {
        let class = dex_class(env, activity, &FENETRE, "dev.naflow.android.Fenetre")?;
        env.call_static_method(
            class,
            jni_str!("garderEcranAllume"),
            jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(activity), JValue::Bool(on)],
        )?;
        Ok(())
    })
}

/// Garde l'écran allumé (`FLAG_KEEP_SCREEN_ON` de la fenêtre, posé sur le thread UI) tant
/// que l'app est au premier plan, ou rend la main au système. Aucune permission.
pub fn keep_screen_on(on: bool) -> Result<(), Error> {
    let app = ACTIVITY.read().unwrap_or_else(PoisonError::into_inner).app.clone();
    let Some(app) = app else {
        return Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)"));
    };
    apply_keep_screen_on(&app, on)?;
    ACTIVITY.write().unwrap_or_else(PoisonError::into_inner).keep_screen_on = on;
    Ok(())
}

/// Facteur de taille du texte choisi dans les réglages d'accessibilité
/// (`getResources().getConfiguration().fontScale` : 1,0 = normal, 1,3 = « très grand »…).
pub fn font_scale() -> Result<f32, Error> {
    with_application(|env, context| {
        let resources = env
            .call_method(context, jni_str!("getResources"), jni_sig!("()Landroid/content/res/Resources;"), &[])?
            .l()?;
        let configuration = env
            .call_method(
                &resources,
                jni_str!("getConfiguration"),
                jni_sig!("()Landroid/content/res/Configuration;"),
                &[],
            )?
            .l()?;
        env.get_field(&configuration, jni_str!("fontScale"), jni_sig!("F"))?.f()
    })
}

/// L'adaptateur d'AccessKit pour Android (voir [`install_accessibility`]).
pub use accesskit_android::InjectingAdapter as AccessibilityAdapter;

/// Lecteurs d'écran (TalkBack, B-030b, [ADR 0020]) : pose l'adaptateur d'AccessKit sur la vue
/// de NativeActivity, celle qui reçoit l'écran entier.
///
/// La vue est trouvée par l'API **publique**
/// (`getWindow().getDecorView().findViewById(android.R.id.content).getChildAt(0)`), pas par
/// le champ privé `mNativeContentView`, qu'Android 9 et plus peuvent refuser. L'adaptateur
/// installe lui-même son délégué sur le thread UI. À n'appeler qu'une fois par vue : un
/// second délégué sur la même vue fait paniquer `accesskit_android`.
///
/// `activation` et `action` sont appelés sur le thread UI de Java : ils ne doivent pas
/// toucher à l'arbre de l'interface, mais passer par la file de l'ADR 0014.
///
/// [ADR 0020]: https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0020-accessibilite-accesskit.md
pub fn install_accessibility(
    activation: impl 'static + accesskit::ActivationHandler + Send,
    action: impl 'static + accesskit::ActionHandler + Send,
) -> Result<accesskit_android::InjectingAdapter, Error> {
    let app = ACTIVITY.read().unwrap_or_else(PoisonError::into_inner).app.clone();
    let Some(app) = app else {
        return Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)"));
    };
    with_activity(&app, move |env, activity| {
        let window = env.call_method(activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        // android.R.id.content
        const CONTENT: i32 = 0x0102_0002;
        let content = env
            .call_method(&decor, jni_str!("findViewById"), jni_sig!("(I)Landroid/view/View;"), &[JValue::Int(CONTENT)])?
            .l()?;
        if content.is_null() {
            return Err(JniError::NullPtr("android.R.id.content"));
        }
        let view = env
            .call_method(&content, jni_str!("getChildAt"), jni_sig!("(I)Landroid/view/View;"), &[JValue::Int(0)])?
            .l()?;
        if view.is_null() {
            return Err(JniError::NullPtr("vue de NativeActivity"));
        }
        let class = env.call_method(&view, jni_str!("getClass"), jni_sig!("()Ljava/lang/Class;"), &[])?.l()?;
        let name = env.call_method(&class, jni_str!("getName"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        let name: String = env.cast_local::<JString>(name)?.to_string();
        log::info!("accessibilité : adaptateur posé sur {name}");
        Ok(accesskit_android::InjectingAdapter::new(env, &view, activation, action))
    })
}

/// Le lien qui a lancé l'activité (`getIntent().getDataString()`), s'il y en a un.
pub fn launch_url() -> Result<Option<String>, Error> {
    let app = ACTIVITY.read().unwrap_or_else(PoisonError::into_inner).app.clone();
    let Some(app) = app else {
        return Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)"));
    };
    with_activity(&app, |env, activity| {
        let intent =
            env.call_method(activity, jni_str!("getIntent"), jni_sig!("()Landroid/content/Intent;"), &[])?.l()?;
        if intent.is_null() {
            return Ok(None);
        }
        let data = env.call_method(&intent, jni_str!("getDataString"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        if data.is_null() {
            return Ok(None);
        }
        let data = env.cast_local::<JString>(data)?.try_to_string(env)?;
        Ok((!data.is_empty()).then_some(data))
    })
}

/// Pour chaque permission Android de `names` (`"android.permission.CAMERA"`…) : accordée
/// (`checkSelfPermission`), et faut-il expliquer avant de redemander
/// (`shouldShowRequestPermissionRationale`, vrai après un refus). Ne demande rien et
/// n'affiche rien. Une permission absente du manifeste n'est jamais accordée.
pub fn permission_states(names: &[&str]) -> Result<Vec<(bool, bool)>, Error> {
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let app = ACTIVITY.read().unwrap_or_else(PoisonError::into_inner).app.clone();
    let Some(app) = app else {
        return Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)"));
    };
    with_activity(&app, |env, activity| {
        let mut states = Vec::with_capacity(names.len());
        for name in names {
            let permission = env.new_string(name)?;
            // PackageManager.PERMISSION_GRANTED vaut 0.
            let granted = env
                .call_method(
                    activity,
                    jni_str!("checkSelfPermission"),
                    jni_sig!("(Ljava/lang/String;)I"),
                    &[JValue::Object(&permission)],
                )?
                .i()?
                == 0;
            let rationale = !granted
                && env
                    .call_method(
                        activity,
                        jni_str!("shouldShowRequestPermissionRationale"),
                        jni_sig!("(Ljava/lang/String;)Z"),
                        &[JValue::Object(&permission)],
                    )?
                    .z()?;
            states.push((granted, rationale));
        }
        Ok(states)
    })
}

/// Code de requête des demandes de permission (« NF ») : aucune réponse n'est lue par code.
const PERMISSION_REQUEST_CODE: i32 = 0x4E46;

/// Lecture du focus fournie par une coque qui affiche l'interface dans sa propre fenêtre.
type FocusCheck = Box<dyn Fn() -> Result<bool, String> + Send + Sync>;
static FOCUS_CHECK: RwLock<Option<FocusCheck>> = RwLock::new(None);

/// Pour une coque qui affiche l'interface dans **sa propre fenêtre** (la coque web : un
/// `Dialog` plein écran) : la fenêtre de l'activité n'a alors jamais le focus, et le suivi
/// d'une demande de permission doit lire celui de la fenêtre de la coque.
pub fn set_window_focus_check(check: impl Fn() -> Result<bool, String> + Send + Sync + 'static) {
    *FOCUS_CHECK.write().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(check));
}

fn has_window_focus(app: &AndroidApp) -> Result<bool, Error> {
    if let Some(check) = FOCUS_CHECK.read().unwrap_or_else(PoisonError::into_inner).as_ref() {
        return check().map_err(Error::new);
    }
    with_activity(app, |env, activity| env.call_method(activity, jni_str!("hasWindowFocus"), jni_sig!("()Z"), &[])?.z())
}

/// Demande les permissions `names` à l'utilisateur, puis appelle `done` **sur un thread
/// d'arrière-plan** avec leur état ([`permission_states`]) une fois la demande terminée, et
/// la façon dont elle s'est terminée ([`crate::suivi::Fin::Repondu`] si la fenêtre du
/// système a été vue, [`crate::suivi::Fin::SansFenetre`] sinon).
///
/// `NativeActivity` ne transmet pas `onRequestPermissionsResult` : la fin de la demande se
/// voit au focus de la fenêtre de l'app, qu'elle perd pendant que la fenêtre du système est
/// affichée et retrouve ensuite (ADR 0015, [`crate::suivi`]).
///
/// `refused_before` : la permission a déjà été refusée (B-098c). Le délai d'apparition est
/// alors court : si Android ne montre rien, c'est un refus définitif connu.
pub fn request_permissions(
    names: &[&str],
    refused_before: bool,
    done: impl FnOnce(Result<(Vec<(bool, bool)>, crate::suivi::Fin), Error>) + Send + 'static,
) {
    use crate::suivi::{suivre, Delais, Fin};
    let app = ACTIVITY.read().unwrap_or_else(PoisonError::into_inner).app.clone();
    let Some(app) = app else {
        return done(Err(Error::new("activité Android inconnue (l'app n'a pas été lancée par naflow-shell)")));
    };
    if let Some(e) = dex_missing() {
        return done(Err(e));
    }
    let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    let sent = with_activity(&app, |env, activity| {
        let class = dex_class(env, activity, &PERMISSIONS, "dev.naflow.android.Permissions")?;
        let array = env.new_object_array(names.len() as i32, jni_str!("java/lang/String"), JObject::null())?;
        for (i, name) in names.iter().enumerate() {
            let name = env.new_string(name)?;
            array.set_element(env, i, &name)?;
        }
        env.call_static_method(
            class,
            jni_str!("demander"),
            jni_sig!("(Landroid/app/Activity;[Ljava/lang/String;I)V"),
            &[JValue::Object(activity), JValue::Object(&array), JValue::Int(PERMISSION_REQUEST_CODE)],
        )?;
        Ok(())
    });
    if let Err(e) = sent {
        return done(Err(e));
    }
    std::thread::spawn(move || {
        let result = (|| {
            let delais = if refused_before { Delais::deja_refusee() } else { Delais::default() };
            let fin = suivre(delais, || has_window_focus(&app), std::thread::sleep)?;
            if fin == Fin::SansReponse {
                return Err(Error::new("pas de réponse à la demande de permission"));
            }
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            Ok((permission_states(&names)?, fin))
        })();
        done(result);
    });
}

/// Les permissions déclarées dans le manifeste de l'app (`"android.permission.CAMERA"`…),
/// lues par `PackageManager` : une permission absente ne peut jamais être accordée.
pub fn declared_permissions() -> Result<Vec<String>, Error> {
    with_application(|env, context| {
        let manager = env
            .call_method(
                context,
                jni_str!("getPackageManager"),
                jni_sig!("()Landroid/content/pm/PackageManager;"),
                &[],
            )?
            .l()?;
        let package =
            env.call_method(context, jni_str!("getPackageName"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        // PackageManager.GET_PERMISSIONS = 4096.
        let info = env
            .call_method(
                &manager,
                jni_str!("getPackageInfo"),
                jni_sig!("(Ljava/lang/String;I)Landroid/content/pm/PackageInfo;"),
                &[JValue::Object(&package), JValue::Int(4096)],
            )?
            .l()?;
        let names = env.get_field(&info, jni_str!("requestedPermissions"), jni_sig!("[Ljava/lang/String;"))?.l()?;
        if names.is_null() {
            return Ok(Vec::new());
        }
        let names = env.cast_local::<jni::objects::JObjectArray<JString>>(names)?;
        let count = names.len(env)?;
        let mut declared = Vec::with_capacity(count);
        for i in 0..count {
            let name = names.get_element(env, i)?;
            if !name.is_null() {
                declared.push(name.try_to_string(env)?);
            }
        }
        Ok(declared)
    })
}

/// Fichier de préférences de l'app où est gardé le repère « déjà refusée » (B-098c).
const PERMISSION_PREFS: &str = "dev.naflow.permissions";

fn permission_prefs<'local>(env: &mut Env<'local>, context: &JObject<'_>) -> Result<JObject<'local>, JniError> {
    let name = env.new_string(PERMISSION_PREFS)?;
    // Context.MODE_PRIVATE = 0.
    env.call_method(
        context,
        jni_str!("getSharedPreferences"),
        jni_sig!("(Ljava/lang/String;I)Landroid/content/SharedPreferences;"),
        &[JValue::Object(&name), JValue::Int(0)],
    )?
    .l()
}

/// `true` si l'une des permissions `names` a déjà été refusée par l'utilisateur (repère gardé
/// d'une session à l'autre dans les préférences de l'app).
pub fn permission_refused_before(names: &[&str]) -> Result<bool, Error> {
    if names.is_empty() {
        return Ok(false);
    }
    with_application(|env, context| {
        let prefs = permission_prefs(env, context)?;
        for name in names {
            let key = env.new_string(name)?;
            let refused = env
                .call_method(
                    &prefs,
                    jni_str!("getBoolean"),
                    jni_sig!("(Ljava/lang/String;Z)Z"),
                    &[JValue::Object(&key), JValue::Bool(false)],
                )?
                .z()?;
            if refused {
                return Ok(true);
            }
        }
        Ok(false)
    })
}

/// Pose (`true`) ou efface (`false`) le repère « déjà refusée » des permissions `names`. Un
/// échec est aussi journalisé.
pub fn set_permission_refused(names: &[&str], refused: bool) -> Result<(), Error> {
    if names.is_empty() {
        return Ok(());
    }
    let result = with_application(|env, context| {
        let prefs = permission_prefs(env, context)?;
        let editor = env
            .call_method(&prefs, jni_str!("edit"), jni_sig!("()Landroid/content/SharedPreferences$Editor;"), &[])?
            .l()?;
        for name in names {
            let key = env.new_string(name)?;
            env.call_method(
                &editor,
                jni_str!("putBoolean"),
                jni_sig!("(Ljava/lang/String;Z)Landroid/content/SharedPreferences$Editor;"),
                &[JValue::Object(&key), JValue::Bool(refused)],
            )?;
        }
        env.call_method(&editor, jni_str!("apply"), jni_sig!("()V"), &[])?;
        Ok(())
    });
    if let Err(e) = &result {
        log::warn!("permissions : repère « déjà refusée » non enregistré : {e}");
    }
    result
}
