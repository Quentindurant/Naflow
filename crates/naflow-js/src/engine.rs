//! Le moteur JavaScript (QuickJS) et les fonctions que le noyau lui offre (`__naflow`).
//!
//! Un moteur par thread : l'arbre d'interface de Naflow est lui-même local au thread, et
//! chaque test headless tourne dans son propre thread.
//!
//! **Pas d'appel JavaScript imbriqué.** Les fonctions `__naflow.*` ne rappellent jamais le
//! JavaScript : elles écrivent dans des cellules (signaux Rust), ce qui met à jour les nœuds
//! en Rust. Quand un événement doit être transmis au JavaScript alors qu'il s'exécute déjà
//! (par exemple une saisie modifiée par le code lui-même), il est mis en file et traité dès
//! que le JavaScript rend la main.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use naflow::reactive::{create_root, signal, Owner, Signal};
use rquickjs::{Context, Ctx, Function, Object, Runtime};
use serde_json::Value;

/// Ce que le JavaScript partage avec le noyau.
pub(crate) struct Registry {
    owner: Owner,
    pub(crate) cells: HashMap<u32, Signal<Value>>,
    pub(crate) slots: HashMap<u32, Signal<Option<Rc<Value>>>>,
    pub(crate) inputs: HashMap<u32, (Signal<String>, Option<u32>)>,
    next: u32,
}

/// Ce qui attend que le JavaScript rende la main.
enum Job {
    /// Un événement : `__naflow_dispatch(id, arg)`.
    Dispatch(u32, Option<String>),
    /// L'adresse affichée a changé : `__naflow_location(path)`.
    Location(String),
}

struct Engine {
    // L'ordre compte : le contexte est libéré avant le runtime.
    context: Context,
    _runtime: Runtime,
    busy: Cell<bool>,
    queue: RefCell<VecDeque<Job>>,
}

thread_local! {
    static ENGINE: RefCell<Option<Rc<Engine>>> = const { RefCell::new(None) };
    pub(crate) static REGISTRY: RefCell<Option<Registry>> = const { RefCell::new(None) };
    /// Navigations demandées par le JavaScript (`router.push`…) : appliquées quand il a
    /// rendu la main, car construire l'écran demande de l'appeler à nouveau.
    static NAVIGATION: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
    static NAVIGATING: Cell<bool> = const { Cell::new(false) };
}

fn with_registry<R>(f: impl FnOnce(&mut Registry) -> R) -> Option<R> {
    REGISTRY.with(|r| r.borrow_mut().as_mut().map(f))
}

fn next_id(r: &mut Registry) -> u32 {
    r.next += 1;
    r.next
}

fn parse(json: &str) -> Value {
    serde_json::from_str(json).unwrap_or(Value::Null)
}

/// Valeur d'une cellule (suivie : un effet qui la lit est relancé quand elle change).
pub(crate) fn cell(id: u32) -> Value {
    let sig = with_registry(|r| r.cells.get(&id).copied()).flatten();
    sig.filter(|s| s.is_alive()).map(|s| s.get()).unwrap_or(Value::Null)
}

/// Contenu d'un emplacement dynamique (suivi).
pub(crate) fn slot(id: u32) -> Option<Rc<Value>> {
    let sig = with_registry(|r| r.slots.get(&id).copied()).flatten();
    sig.filter(|s| s.is_alive()).and_then(|s| s.get())
}

/// Le signal d'un champ de saisie, et le rappel JavaScript à prévenir quand il change.
pub(crate) fn input(id: u32) -> Option<(Signal<String>, Option<u32>)> {
    with_registry(|r| r.inputs.get(&id).copied()).flatten()
}

/// Les fonctions `__naflow.*` offertes au JavaScript.
fn install_host(ctx: &Ctx<'_>) -> rquickjs::Result<()> {
    let host = Object::new(ctx.clone())?;

    host.set(
        "cell",
        Function::new(ctx.clone(), |json: String| -> u32 {
            with_registry(|r| {
                let id = next_id(r);
                let s = r.owner.run_in(|| signal(parse(&json)));
                r.cells.insert(id, s);
                id
            })
            .unwrap_or(0)
        })?,
    )?;
    host.set(
        "set",
        Function::new(ctx.clone(), |id: u32, json: String| {
            if let Some(s) = with_registry(|r| r.cells.get(&id).copied()).flatten() {
                s.set_if_changed(parse(&json));
            }
        })?,
    )?;
    host.set(
        "slot",
        Function::new(ctx.clone(), |json: String| -> u32 {
            with_registry(|r| {
                let id = next_id(r);
                let value = parse(&json);
                let s = r.owner.run_in(|| signal((!value.is_null()).then(|| Rc::new(value))));
                r.slots.insert(id, s);
                id
            })
            .unwrap_or(0)
        })?,
    )?;
    host.set(
        "fill",
        Function::new(ctx.clone(), |id: u32, json: String| {
            if let Some(s) = with_registry(|r| r.slots.get(&id).copied()).flatten() {
                let value = parse(&json);
                s.set((!value.is_null()).then(|| Rc::new(value)));
            }
        })?,
    )?;
    host.set(
        "input",
        Function::new(ctx.clone(), |initial: String, on_change: Option<u32>| -> u32 {
            with_registry(|r| {
                let id = next_id(r);
                let s = r.owner.run_in(|| signal(initial));
                r.inputs.insert(id, (s, on_change));
                id
            })
            .unwrap_or(0)
        })?,
    )?;
    host.set(
        "setInput",
        Function::new(ctx.clone(), |id: u32, text: String| {
            if let Some((s, _)) = input(id) {
                s.set_if_changed(text);
            }
        })?,
    )?;
    host.set(
        "free",
        Function::new(ctx.clone(), |json: String| {
            let ids: Vec<u32> = serde_json::from_str(&json).unwrap_or_default();
            with_registry(|r| {
                for id in ids {
                    r.cells.remove(&id);
                    r.slots.remove(&id);
                    r.inputs.remove(&id);
                }
            });
        })?,
    )?;
    host.set(
        "nativeAsync",
        Function::new(ctx.clone(), |name: String, arg: String, callback: u32| {
            crate::modules::native_async(&name, &arg, callback)
        })?,
    )?;
    host.set(
        "native",
        Function::new(ctx.clone(), |name: String, arg: String| -> String { crate::modules::native(&name, &arg) })?,
    )?;
    host.set(
        "navigate",
        Function::new(ctx.clone(), |kind: String, path: String| {
            NAVIGATION.with(|n| n.borrow_mut().push_back((kind, path)));
        })?,
    )?;
    host.set(
        "log",
        Function::new(ctx.clone(), |level: u32, message: String| match level {
            2 => log::error!("[js] {message}"),
            1 => log::warn!("[js] {message}"),
            _ => log::info!("[js] {message}"),
        })?,
    )?;
    ctx.globals().set("__naflow", host)?;
    ctx.eval::<(), _>(
        r#"globalThis.console = {
            log: (...a) => __naflow.log(0, a.map(String).join(" ")),
            info: (...a) => __naflow.log(0, a.map(String).join(" ")),
            warn: (...a) => __naflow.log(1, a.map(String).join(" ")),
            error: (...a) => __naflow.log(2, a.map(String).join(" ")),
        };"#,
    )?;
    Ok(())
}

/// Message lisible d'une exception JavaScript (message et pile d'appels).
fn exception(ctx: &Ctx<'_>, error: rquickjs::Error) -> String {
    if !matches!(error, rquickjs::Error::Exception) {
        return error.to_string();
    }
    let value = ctx.catch();
    if let Some(obj) = value.as_object() {
        let message: String = obj.get("message").unwrap_or_default();
        let stack: String = obj.get("stack").unwrap_or_default();
        let name: String = obj.get("name").unwrap_or_else(|_| "Error".into());
        return if stack.trim().is_empty() {
            format!("{name}: {message}")
        } else {
            format!("{name}: {message}\n{stack}")
        };
    }
    value.get::<String>().unwrap_or_else(|_| "exception JavaScript".into())
}

/// Exécute les tâches en attente de QuickJS : suites des promesses (`.then`, `await`).
/// Sans cela, une fonction `async` s'arrêterait à son premier `await`. Une tâche qui lève
/// une exception est journalisée et n'empêche pas les suivantes.
fn run_jobs(ctx: &Ctx<'_>) {
    // Borne de sécurité : une chaîne de promesses infinie ne bloque pas l'interface.
    for _ in 0..10_000 {
        match ctx.drain_jobs() {
            Ok(()) => return,
            Err(job) => {
                let message = job
                    .into_value(ctx)
                    .ok()
                    .and_then(|v| {
                        let obj = v.as_object()?.clone();
                        let message: String = obj.get("message").ok()?;
                        let name: String = obj.get("name").unwrap_or_else(|_| "Error".into());
                        Some(format!("{name}: {message}"))
                    })
                    .unwrap_or_else(|| "exception dans une promesse".into());
                log::error!("naflow-js : promesse rejetée sans gestionnaire : {message}");
            }
        }
    }
    log::error!("naflow-js : trop de tâches JavaScript enchaînées, arrêt");
}

/// Démarre le moteur de ce thread, exécute le bundle puis `__naflow_main()` ; renvoie la
/// description de l'interface.
pub(crate) fn start(bundle: &str) -> Result<Value, String> {
    let runtime = Runtime::new().map_err(|e| format!("moteur JavaScript : {e}"))?;
    // Garde-fous : mémoire et pile bornées (un bundle fautif ne fait pas tomber l'app).
    runtime.set_memory_limit(256 * 1024 * 1024);
    runtime.set_max_stack_size(1024 * 1024);
    let context = Context::full(&runtime).map_err(|e| format!("moteur JavaScript : {e}"))?;
    let engine =
        Rc::new(Engine { context, _runtime: runtime, busy: Cell::new(false), queue: RefCell::new(VecDeque::new()) });
    let (_, owner) = create_root(|| ());
    REGISTRY.with(|r| {
        *r.borrow_mut() =
            Some(Registry { owner, cells: HashMap::new(), slots: HashMap::new(), inputs: HashMap::new(), next: 0 })
    });
    ENGINE.with(|e| *e.borrow_mut() = Some(engine.clone()));

    engine.busy.set(true);
    let result = engine.context.with(|ctx| -> Result<String, String> {
        install_host(&ctx).map_err(|e| exception(&ctx, e))?;
        ctx.eval::<(), _>(bundle).map_err(|e| exception(&ctx, e))?;
        let main: Function = ctx.globals().get("__naflow_main").map_err(|_| {
            "le bundle n'appelle pas mount(App) de @naflow/ui (fonction __naflow_main absente)".to_string()
        })?;
        let json = main.call::<_, String>(()).map_err(|e| exception(&ctx, e));
        run_jobs(&ctx);
        json
    });
    engine.busy.set(false);
    drain(&engine);
    navigate_pending();
    let json = result?;
    serde_json::from_str(&json).map_err(|e| format!("description d'interface invalide : {e}"))
}

/// Transmet un événement au JavaScript (`__naflow_dispatch(id, arg)`), tout de suite, ou dès
/// que le JavaScript a rendu la main s'il est en cours d'exécution.
pub(crate) fn dispatch(id: u32, arg: Option<String>) {
    push_job(Job::Dispatch(id, arg));
}

/// Prévient le JavaScript que l'adresse affichée a changé (`pathname()` de `@naflow/ui`).
pub(crate) fn location(path: String) {
    push_job(Job::Location(path));
}

fn push_job(job: Job) {
    let Some(engine) = ENGINE.with(|e| e.borrow().clone()) else { return };
    engine.queue.borrow_mut().push_back(job);
    if !engine.busy.get() {
        drain(&engine);
        navigate_pending();
    }
}

fn drain(engine: &Engine) {
    loop {
        let next = engine.queue.borrow_mut().pop_front();
        let Some(job) = next else { break };
        engine.busy.set(true);
        engine.context.with(|ctx| {
            let call = match job {
                Job::Dispatch(id, arg) => {
                    ctx.globals().get::<_, Function>("__naflow_dispatch").and_then(|f| f.call::<_, ()>((id, arg)))
                }
                // Facultatif : un bundle sans routeur n'écoute pas l'adresse.
                Job::Location(path) => match ctx.globals().get::<_, Option<Function>>("__naflow_location") {
                    Ok(Some(f)) => f.call::<_, ()>((path,)),
                    other => other.map(|_| ()),
                },
            }
            .map_err(|e| exception(&ctx, e));
            if let Err(message) = call {
                log::error!("naflow-js : erreur dans un gestionnaire d'événement : {message}");
            }
            run_jobs(&ctx);
        });
        engine.busy.set(false);
    }
}

/// Applique les navigations demandées par le JavaScript, une fois qu'il a rendu la main.
/// Jamais imbriqué : une navigation demandée pendant qu'on en applique une attend son tour.
fn navigate_pending() {
    if NAVIGATING.with(|n| n.replace(true)) {
        return;
    }
    loop {
        let next = NAVIGATION.with(|n| n.borrow_mut().pop_front());
        let Some((kind, path)) = next else { break };
        match kind.as_str() {
            "push" => naflow::router::navigate(&path),
            "replace" => naflow::router::replace(&path),
            "reset" => naflow::router::reset(&path),
            "back" => {
                naflow::router::back();
            }
            other => log::warn!("naflow-js : navigation « {other} » inconnue"),
        }
    }
    NAVIGATING.with(|n| n.set(false));
}

/// Fait construire par le JavaScript l'écran (ou le layout) `id` de `@naflow/ui` avec ces
/// paramètres : `__naflow_screen(id, params)` rend `{dispose, node}`. Appelé par le
/// routeur quand le JavaScript a rendu la main ; refusé s'il s'exécute (pas d'appel
/// imbriqué : un routeur placé dans un contenu conditionnel n'est pas pris en charge).
pub(crate) fn screen(id: u32, params: &Value) -> Result<(Option<u32>, Value), String> {
    let Some(engine) = ENGINE.with(|e| e.borrow().clone()) else { return Err("moteur JavaScript arrêté".into()) };
    if engine.busy.get() {
        return Err("écran demandé pendant que le JavaScript s'exécute (routeur dans un contenu conditionnel ?)".into());
    }
    engine.busy.set(true);
    let json = engine.context.with(|ctx| {
        let r = ctx
            .globals()
            .get::<_, Function>("__naflow_screen")
            .and_then(|f| f.call::<_, String>((id, params.to_string())))
            .map_err(|e| exception(&ctx, e));
        run_jobs(&ctx);
        r
    });
    engine.busy.set(false);
    drain(&engine);
    let value: Value = serde_json::from_str(&json?).map_err(|e| format!("écran invalide : {e}"))?;
    let dispose = value.get("dispose").and_then(Value::as_u64).map(|id| id as u32);
    Ok((dispose, value.get("node").cloned().unwrap_or(Value::Null)))
}
