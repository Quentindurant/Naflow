//! Pont JNI entre la classe Java de la coque (`dev.naflow.web.WebShell`) et Rust.
//!
//! Code `unsafe` : deux endroits seulement, chacun justifié par un commentaire `SAFETY`
//! (ADR 0011) : la lecture de la référence JNI de l'activité fournie par
//! `android-activity`, et l'enregistrement des méthodes natives `decide` et `bridge`.

use std::fmt;
use std::sync::{OnceLock, RwLock};

use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::{jint, jobject};
use jni::{jni_sig, jni_str, native_method, Env, JavaVM, NativeMethod};
use naflow_web::WebShell;
use naflow_web_bridge::Bridge;

use crate::{navigation_code, Lifecycle, ShellOptions};

/// La classe Java de la coque, compilée en dex par `build.rs` (vide si les outils manquaient).
static DEX: &[u8] = include_bytes!(env!("NAFLOW_WEB_DEX"));
/// Pourquoi le dex est vide, le cas échéant.
const DEX_ERROR: &str = include_str!(env!("NAFLOW_WEB_DEX_ERREUR"));

/// Configuration de la coque, lue par la méthode native `decide`. Remplaçable : Android peut
/// créer une nouvelle instance de l'activité dans le même processus (app rouverte après le
/// bouton retour, relance depuis une autre app), et `android_main` est alors rappelé.
static SHELL: RwLock<Option<WebShell>> = RwLock::new(None);
/// Le pont `window.naflow` de la coque, lu par la méthode native `bridge`.
static BRIDGE: RwLock<Option<Bridge>> = RwLock::new(None);
/// Méthodes du pont choisies par l'app (`[web] pont`) ; `None` : liste par défaut.
static BRIDGE_METHODS: RwLock<Option<Vec<String>>> = RwLock::new(None);

/// Choisit les méthodes du pont `window.naflow` ouvertes au site, avant [`run_with`] :
/// `AppConfig::web_bridge_methods()` de `naflow.toml` (`[web] pont`). `None` garde la liste
/// par défaut ; une liste vide coupe le pont (aucun script injecté dans les pages).
pub fn set_bridge_methods(methods: Option<&[String]>) {
    if let Ok(mut guard) = BRIDGE_METHODS.write() {
        *guard = methods.map(<[String]>::to_vec);
    }
}
/// La classe Java, chargée une fois par processus puis réutilisée par chaque activité.
static CLASS: OnceLock<Global<JClass<'static>>> = OnceLock::new();

/// `decide(String) -> int`, appelée par Java à chaque navigation. Une erreur ou une panique
/// est journalisée et renvoie 0, c'est-à-dire [`crate::BLOCKED`].
// `native_method!` (jni 0.22) appelle `AtomicBool::fetch_update`, déprécié depuis Rust 1.100 :
// l'avertissement vient du code généré par la macro, pas du nôtre. À retirer quand jni
// publiera une version corrigée.
#[allow(deprecated)]
const DECIDE: NativeMethod = native_method! {
    static fn decide(url: JString) -> jint,
    error_policy = LogErrorAndDefault,
};

fn decide<'local>(env: &mut Env<'local>, _class: JClass<'local>, url: JString<'local>) -> Result<jint, JniError> {
    let url = url.try_to_string(env)?;
    let code = match SHELL.read() {
        Ok(guard) => guard.as_ref().map_or(crate::BLOCKED, |shell| navigation_code(shell.decide(&url))),
        Err(_) => crate::BLOCKED,
    };
    Ok(code)
}

/// `bridge(String, String, int) -> String`, appelée par Java (thread UI) pour chaque message
/// du pont, avec l'URL de la page affichée et le numéro de son port. Renvoie la réponse, ou
/// `null` si elle viendra plus tard (méthode asynchrone : [`send_reply`]). Une erreur ou une
/// panique est journalisée et renvoie aussi `null` : la page ne reçoit pas de réponse.
#[allow(deprecated)]
const BRIDGE_METHOD: NativeMethod = native_method! {
    static fn bridge(page_url: JString, message: JString, generation: jint) -> JString,
    error_policy = LogErrorAndDefault,
};

fn bridge<'local>(
    env: &mut Env<'local>,
    _class: JClass<'local>,
    page_url: JString<'local>,
    message: JString<'local>,
    generation: jint,
) -> Result<JString<'local>, JniError> {
    let page_url = page_url.try_to_string(env)?;
    let message = message.try_to_string(env)?;
    let reply = match BRIDGE.read() {
        Ok(guard) => match guard.as_ref() {
            Some(bridge) => bridge.handle_async(&page_url, &message, move |reply| send_reply(generation, reply)),
            None => return Err(JniError::NullPtr("pont non initialisé")),
        },
        Err(_) => return Err(JniError::NullPtr("pont indisponible")),
    };
    match reply {
        Some(reply) => env.new_string(reply),
        None => Ok(JString::null()),
    }
}

/// Le focus de la fenêtre de la WebView (`WebShell.aLeFocus`), depuis n'importe quel thread.
fn web_window_has_focus() -> Result<bool, String> {
    let class = CLASS.get().ok_or("classe Java de la coque absente")?;
    let vm = JavaVM::singleton().map_err(|e| e.to_string())?;
    vm.attach_current_thread(|env| -> Result<bool, JniError> {
        env.call_static_method(class, jni_str!("aLeFocus"), jni_sig!("()Z"), &[])?.z()
    })
    .map_err(|e| e.to_string())
}

/// Envoie une réponse différée du pont (`WebShell.repondre`), depuis n'importe quel thread :
/// Java la poste sur le thread UI, au port `generation` s'il est toujours celui de la page.
fn send_reply(generation: jint, reply: String) {
    let Some(class) = CLASS.get() else {
        log::error!("pont : réponse différée sans classe Java");
        return;
    };
    let sent = JavaVM::singleton().and_then(|vm| {
        vm.attach_current_thread(|env| -> Result<(), JniError> {
            env.with_local_frame(8, |env| -> Result<(), JniError> {
                let reply = env.new_string(reply)?;
                env.call_static_method(
                    class,
                    jni_str!("repondre"),
                    jni_sig!("(ILjava/lang/String;)V"),
                    &[JValue::Int(generation), JValue::Object(&reply)],
                )?;
                Ok(())
            })
        })
    });
    if let Err(e) = sent {
        log::error!("pont : réponse différée non envoyée : {e}");
    }
}

/// Échec du lancement de la coque.
#[derive(Debug)]
pub enum StartError {
    /// La bibliothèque a été compilée sans la classe Java (SDK Android ou `javac` absent).
    MissingDex(&'static str),
    /// Un appel JNI a échoué.
    Jni(JniError),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::MissingDex(reason) => write!(f, "classe Java de la coque absente de l'APK : {reason}"),
            StartError::Jni(e) => write!(f, "appel JNI en échec : {e}"),
        }
    }
}

impl std::error::Error for StartError {}

impl From<JniError> for StartError {
    fn from(e: JniError) -> Self {
        StartError::Jni(e)
    }
}

/// Appelle `f` avec l'activité Java de `app`.
fn with_activity<T>(
    env: &mut Env<'_>,
    app: &AndroidApp,
    f: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Result<T, JniError>,
) -> Result<T, JniError> {
    let raw_activity = app.activity_as_ptr() as jobject;
    // SAFETY : `activity_as_ptr` renvoie une référence globale JNI valide tant que `app`
    // existe ; elle est seulement empruntée le temps de cet appel (pas d'`Auto` ni de
    // `Global` qui la libérerait), comme le préconise la doc d'android-activity.
    #[allow(unsafe_code)]
    let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw_activity)? };
    f(env, &activity)
}

/// Charge la classe Java de la coque (une fois par processus) et enregistre `decide`.
fn load_class(env: &mut Env<'_>, activity: &JObject<'_>) -> Result<(), JniError> {
    if CLASS.get().is_some() {
        return Ok(());
    }
    // Chargement du dex en mémoire, avec le chargeur de classes de l'app comme parent.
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
    let name = env.new_string("dev.naflow.web.WebShell")?;
    let class = env
        .call_method(
            &loader,
            jni_str!("loadClass"),
            jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&name)],
        )?
        .l()?;
    let class = env.cast_local::<JClass>(class)?;

    // SAFETY : `DECIDE` et `BRIDGE_METHOD` sont construits par `native_method!`, qui vérifie
    // à la compilation que `decide` a la signature `(Ljava/lang/String;)I` et `bridge` la
    // signature `(Ljava/lang/String;Ljava/lang/String;I)Ljava/lang/String;` de méthodes
    // statiques ; les méthodes Java sont bien `static native int decide(String)` et
    // `static native String bridge(String, String, int)` (vérifié par le test
    // `signatures_java_attendues_par_rust`).
    #[allow(unsafe_code)]
    unsafe {
        env.register_native_methods(&class, &[DECIDE, BRIDGE_METHOD])?;
    }
    let global = env.new_global_ref(&class)?;
    let _ = CLASS.set(global);
    Ok(())
}

/// Affiche `shell.start_url()` dans une WebView plein écran et branche la politique de
/// navigation. Revient tout de suite : la WebView est créée sur le thread UI.
///
/// Peut être appelée à nouveau pour une nouvelle instance de l'activité dans le même
/// processus : la configuration est remplacée et l'ancienne WebView fermée.
pub fn start(app: &AndroidApp, shell: WebShell) -> Result<(), StartError> {
    start_with(app, shell, ShellOptions::default())
}

/// [`start`] avec une apparence : couleur de lancement (voir [`ShellOptions`]).
pub fn start_with(app: &AndroidApp, shell: WebShell, options: ShellOptions) -> Result<(), StartError> {
    if DEX.is_empty() {
        return Err(StartError::MissingDex(DEX_ERROR));
    }
    let start_url = shell.start_url().to_string();
    let methods = BRIDGE_METHODS.read().ok().and_then(|g| g.clone());
    let bridge = match crate::bridge_for(shell.clone(), methods.as_deref()) {
        Ok(bridge) => bridge,
        Err(e) => {
            // Liste invalide (naflow.toml la valide déjà) : pont coupé plutôt qu'ouvert.
            log::error!("coque web : pont window.naflow coupé : {e}");
            None
        }
    };
    // Permissions du manifeste : une demande d'une permission absente est refusée tout de
    // suite (`not_declared`), au lieu d'une fenêtre qu'Android n'afficherait pas.
    let bridge = bridge.map(|bridge| match naflow_android::declared_permissions() {
        Ok(declared) => bridge.with_declared_permissions(declared),
        Err(e) => {
            log::error!("coque web : permissions du manifeste illisibles ({e}) : pas de contrôle");
            bridge
        }
    });
    let bridge_on = bridge.is_some();
    if let Ok(mut guard) = BRIDGE.write() {
        *guard = bridge;
    }
    if let Ok(mut guard) = SHELL.write() {
        *guard = Some(shell);
    }
    // Les modules natifs appelés par le pont (écran allumé…) ont besoin de l'activité.
    naflow_android::set_activity(app);
    // L'interface est dans la fenêtre de la WebView : c'est son focus qui dit quand une
    // demande de permission se termine.
    naflow_android::set_window_focus_check(web_window_has_focus);
    let vm = JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> Result<(), JniError> {
        with_activity(env, app, |env, activity| {
            load_class(env, activity)?;
            let class = CLASS.get().ok_or(JniError::NullPtr("classe de la coque"))?;
            let url = env.new_string(&start_url)?;
            let (background, with_background) = options.java_background();
            // Pont coupé : pas de script, donc ni `window.naflow` ni port dans les pages.
            let script = if bridge_on { env.new_string(naflow_web_bridge::SCRIPT)? } else { JString::null() };
            env.call_static_method(
                class,
                jni_str!("start"),
                jni_sig!("(Landroid/app/Activity;Ljava/lang/String;IZLjava/lang/String;)V"),
                &[
                    JValue::Object(activity),
                    JValue::Object(&url),
                    JValue::Int(background),
                    JValue::Bool(with_background),
                    JValue::Object(&script),
                ],
            )?;
            Ok(())
        })
    })?;
    Ok(())
}

/// Transmet un évènement du cycle de vie de l'activité de `app` à la classe Java (qui
/// l'exécute sur le thread UI, et seulement si cette activité porte la WebView).
fn notify(app: &AndroidApp, event: Lifecycle) {
    let Some(class) = CLASS.get() else {
        return;
    };
    let result = JavaVM::singleton().and_then(|vm| {
        vm.attach_current_thread(|env| -> Result<(), JniError> {
            with_activity(env, app, |env, activity| {
                let name = match event {
                    Lifecycle::Pause => jni_str!("pause"),
                    Lifecycle::Resume => jni_str!("resume"),
                    Lifecycle::Destroy => jni_str!("destroy"),
                };
                env.call_static_method(
                    class,
                    name,
                    jni_sig!("(Landroid/app/Activity;)V"),
                    &[JValue::Object(activity)],
                )?;
                Ok(())
            })
        })
    });
    if let Err(e) = result {
        log::error!("coque web : {} : {e}", event.java_method());
    }
}

/// Point d'entrée d'une app « coque web » : lance la WebView puis traite le cycle de vie
/// Android jusqu'à la destruction de l'activité. À appeler depuis `android_main`.
///
/// La WebView a sa propre fenêtre et reçoit donc directement les touchers et le clavier.
/// Les rares entrées qui arrivent quand même à la fenêtre native sont rendues au système
/// comme « non traitées » : une entrée jamais rendue bloquerait l'app (ANR).
pub fn run(app: AndroidApp, shell: WebShell) {
    run_with(app, shell, ShellOptions::default());
}

/// [`run`] avec une apparence : couleur de lancement (voir [`ShellOptions`]).
pub fn run_with(app: AndroidApp, shell: WebShell, options: ShellOptions) {
    if let Err(e) = start_with(&app, shell, options) {
        log::error!("coque web : {e}");
    }
    loop {
        let mut input = false;
        let mut lifecycle = None;
        app.poll_events(None, |event| {
            if let PollEvent::Main(main) = event {
                match main {
                    MainEvent::InputAvailable => input = true,
                    MainEvent::Pause => lifecycle = Some(Lifecycle::Pause),
                    MainEvent::Resume { .. } => lifecycle = Some(Lifecycle::Resume),
                    MainEvent::Destroy => lifecycle = Some(Lifecycle::Destroy),
                    _ => {}
                }
            }
        });
        if input {
            match app.input_events_iter() {
                Ok(mut events) => while events.next(|_| InputStatus::Unhandled) {},
                Err(e) => log::error!("coque web : entrées : {e:?}"),
            }
        }
        if let Some(event) = lifecycle {
            notify(&app, event);
            if event == Lifecycle::Destroy {
                return;
            }
        }
    }
}
