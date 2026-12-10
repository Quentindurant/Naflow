//! Pont JNI entre la classe Java de la coque (`dev.naflow.web.WebShell`) et Rust.
//!
//! Code `unsafe` : deux endroits seulement, chacun justifié par un commentaire `SAFETY`
//! (ADR 0011) : la lecture de la référence JNI de l'activité fournie par
//! `android-activity`, et l'enregistrement de la méthode native `decide`.

use std::fmt;
use std::sync::OnceLock;

use android_activity::{AndroidApp, InputStatus, MainEvent, PollEvent};
use jni::errors::{Error as JniError, LogErrorAndDefault};
use jni::objects::{JClass, JObject, JString, JValue};
use jni::refs::Global;
use jni::sys::{jint, jobject};
use jni::{jni_sig, jni_str, native_method, Env, JavaVM, NativeMethod};
use naflow_web::WebShell;

use crate::{navigation_code, Lifecycle};

/// La classe Java de la coque, compilée en dex par `build.rs` (vide si les outils manquaient).
static DEX: &[u8] = include_bytes!(env!("NAFLOW_WEB_DEX"));
/// Pourquoi le dex est vide, le cas échéant.
const DEX_ERROR: &str = include_str!(env!("NAFLOW_WEB_DEX_ERREUR"));

/// Configuration de la coque, lue par la méthode native `decide`.
static SHELL: OnceLock<WebShell> = OnceLock::new();
/// La classe chargée reste référencée pour toute la vie du processus.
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
    let code = match SHELL.get() {
        Some(shell) => navigation_code(shell.decide(&url)),
        None => crate::BLOCKED,
    };
    Ok(code)
}

/// Échec du lancement de la coque.
#[derive(Debug)]
pub enum StartError {
    /// La bibliothèque a été compilée sans la classe Java (SDK Android ou `javac` absent).
    MissingDex(&'static str),
    /// [`start`] a déjà été appelée dans ce processus.
    AlreadyStarted,
    /// Un appel JNI a échoué.
    Jni(JniError),
}

impl fmt::Display for StartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StartError::MissingDex(reason) => write!(f, "classe Java de la coque absente de l'APK : {reason}"),
            StartError::AlreadyStarted => write!(f, "la coque web est déjà lancée"),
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

/// Affiche `shell.start_url()` dans une WebView plein écran et branche la politique de
/// navigation. Revient tout de suite : la WebView est créée sur le thread UI.
pub fn start(app: &AndroidApp, shell: WebShell) -> Result<(), StartError> {
    if DEX.is_empty() {
        return Err(StartError::MissingDex(DEX_ERROR));
    }
    let start_url = shell.start_url().to_string();
    SHELL.set(shell).map_err(|_| StartError::AlreadyStarted)?;
    let vm = JavaVM::singleton()?;
    vm.attach_current_thread(|env| -> Result<(), StartError> {
        let raw_activity = app.activity_as_ptr() as jobject;
        // SAFETY : `activity_as_ptr` renvoie une référence globale JNI valide tant que
        // `app` existe ; elle est seulement empruntée le temps de cet appel (pas d'`Auto`
        // ni de `Global` qui la libérerait), comme le préconise la doc d'android-activity.
        #[allow(unsafe_code)]
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw_activity)? };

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
            env.call_method(&*activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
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

        // SAFETY : `DECIDE` est construit par `native_method!`, qui vérifie à la compilation
        // que `decide` a la signature `(Ljava/lang/String;)I` d'une méthode statique, et
        // la méthode Java `decide` est bien `static native int decide(String)` (vérifié par
        // le test `signatures_java_attendues_par_rust`).
        #[allow(unsafe_code)]
        unsafe {
            env.register_native_methods(&class, &[DECIDE])?;
        }
        let global = env.new_global_ref(&class)?;
        let _ = CLASS.set(global);

        let url = env.new_string(&start_url)?;
        env.call_static_method(
            &class,
            jni_str!("start"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&url)],
        )?;
        Ok(())
    })
}

/// Transmet un évènement du cycle de vie à la classe Java (qui l'exécute sur le thread UI).
fn notify(event: Lifecycle) {
    let Some(class) = CLASS.get() else {
        return;
    };
    let result = JavaVM::singleton().and_then(|vm| {
        vm.attach_current_thread(|env| -> Result<(), JniError> {
            let name = match event {
                Lifecycle::Pause => jni_str!("pause"),
                Lifecycle::Resume => jni_str!("resume"),
                Lifecycle::Destroy => jni_str!("destroy"),
            };
            env.call_static_method(class, name, jni_sig!("()V"), &[])?;
            Ok(())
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
    if let Err(e) = start(&app, shell) {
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
            notify(event);
            if event == Lifecycle::Destroy {
                return;
            }
        }
    }
}
