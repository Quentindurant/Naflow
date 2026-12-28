//! Transforme la description envoyée par `@naflow/ui` en éléments du noyau.
//!
//! Forme d'un nœud : `{"k": "col", "p": {"gap": 16, "onClick": {"$cb": 3}}, "c": [...]}`.
//! Une valeur de propriété est soit littérale, soit une cellule `{"$cell": id}` (valeur
//! réactive), soit un rappel `{"$cb": id}`. Un enfant `{"$slot": id}` est un emplacement
//! dont le contenu change (condition, liste).

use naflow::core::geom::Color;
use naflow::core::prop::Prop;
use naflow::core::view::{AnyView, Element, View};
use naflow::prelude::*;
use serde_json::{Map, Value};

use crate::engine;

/// Couleur `#RGB`, `#RRGGBB`, `#RRGGBBAA` ou nom simple (`white`, `black`, `transparent`).
pub fn color_from_str(text: &str) -> Option<Color> {
    let t = text.trim();
    match t.to_ascii_lowercase().as_str() {
        "white" | "blanc" => return Some(Color::rgb(255, 255, 255)),
        "black" | "noir" => return Some(Color::rgb(0, 0, 0)),
        "transparent" => return Some(Color::rgba(0, 0, 0, 0)),
        _ => {}
    }
    let hex = t.strip_prefix('#')?;
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    let nibble = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok().map(|v| v * 17);
    match hex.len() {
        3 => Some(Color::rgb(nibble(0)?, nibble(1)?, nibble(2)?)),
        6 => Some(Color::rgb(byte(0)?, byte(2)?, byte(4)?)),
        8 => Some(Color::rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
        _ => None,
    }
}

fn cell_id(v: &Value, key: &str) -> Option<u32> {
    v.as_object()?.get(key)?.as_u64().map(|id| id as u32)
}

fn as_f32(v: &Value) -> f32 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(0.0) as f32,
        Value::String(s) => s.trim().parse().unwrap_or(0.0),
        Value::Bool(b) => f32::from(u8::from(*b)),
        _ => 0.0,
    }
}

fn as_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) => {
            let f = n.as_f64().unwrap_or(0.0);
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{}", f as i64)
            } else {
                n.to_string()
            }
        }
        other => other.to_string(),
    }
}

fn as_color(v: &Value) -> Color {
    v.as_str().and_then(color_from_str).unwrap_or(Color::rgba(0, 0, 0, 0))
}

/// Propriété littérale ou réactive (cellule).
fn prop<T: 'static>(v: &Value, convert: fn(&Value) -> T) -> Prop<T> {
    match cell_id(v, "$cell") {
        Some(id) => Prop::Dyn(std::rc::Rc::new(move || convert(&engine::cell(id)))),
        None => Prop::Static(convert(v)),
    }
}

fn is_true(v: &Value) -> bool {
    v.as_bool() == Some(true)
}

/// La vue d'une description.
pub(crate) fn view(desc: &Value) -> AnyView {
    match desc {
        Value::Null | Value::Bool(_) => empty().any(),
        Value::String(_) | Value::Number(_) => text(as_string(desc)).any(),
        Value::Array(items) => col(items.iter().map(view).collect::<Vec<_>>()).any(),
        Value::Object(o) => {
            if o.contains_key("$children") {
                // L'écran courant, à la place choisie par le layout (RFC 0006).
                return match CHILDREN.with(|c| c.borrow_mut().take()) {
                    Some(children) => children,
                    None => error_element("`children` d'un layout placé hors du layout (dans un Show ?)").any(),
                };
            }
            if let Some(id) = cell_id(desc, "$slot") {
                return naflow::core::widgets::dynamic(move || match engine::slot(id) {
                    Some(d) => view(&d),
                    None => empty().any(),
                });
            }
            node(o).any()
        }
    }
}

fn children(o: &Map<String, Value>) -> Vec<AnyView> {
    o.get("c").and_then(Value::as_array).map(|c| c.iter().map(view).collect()).unwrap_or_default()
}

fn node(o: &Map<String, Value>) -> Element {
    let empty_props = Map::new();
    let props = o.get("p").and_then(Value::as_object).unwrap_or(&empty_props);
    let content = || props.get("content").map(|v| prop(v, as_string)).unwrap_or(Prop::Static(String::new()));
    let kind = o.get("k").and_then(Value::as_str).unwrap_or("");
    let el = match kind {
        "router" => router(props),
        "col" => col(children(o)),
        "row" => row(children(o)),
        "stack" => stack(children(o)),
        "card" => card(children(o)),
        "scroll" => scroll(col(children(o))),
        "text" => text(content()),
        "button" => button(content()),
        "button_tonal" => button_tonal(content()),
        "spacer" => spacer(),
        "divider" => divider(),
        "input" => match props.get("$input").and_then(Value::as_u64).and_then(|id| engine::input(id as u32)) {
            Some((value, on_change)) => {
                if let Some(cb) = on_change {
                    // Chaque saisie est transmise au JavaScript (qui met à jour son signal).
                    let mut first = true;
                    naflow::reactive::effect(move || {
                        let text = value.get();
                        if !std::mem::take(&mut first) {
                            engine::dispatch(cb, Some(text));
                        }
                    });
                }
                text_input(value)
            }
            None => return error_view("TextInput : champ inconnu").into_element(),
        },
        other => return error_element(&format!("composant inconnu « {other} »")),
    };
    apply(el, props)
}

thread_local! {
    /// L'écran que le layout en cours de construction doit placer (`{"$children": true}`).
    static CHILDREN: std::cell::RefCell<Option<AnyView>> = const { std::cell::RefCell::new(None) };
}

/// Les paramètres d'une route, pour le JavaScript : `{"id": ["42"], "slug": ["a", "b"]}`.
fn params_json(params: &naflow::router::Params) -> Value {
    Value::Object(params.iter().map(|(name, values)| (name.to_string(), Value::from(values.to_vec()))).collect())
}

/// Un écran (ou un layout) construit par le JavaScript : sa portée JavaScript est libérée
/// quand le routeur détruit l'écran.
fn js_screen(id: u32, params: Value, children: Option<AnyView>) -> AnyView {
    AnyView::new(move || match engine::screen(id, &params) {
        Ok((dispose, desc)) => {
            if let Some(cb) = dispose {
                naflow::reactive::on_cleanup(move || engine::dispatch(cb, None));
            }
            let previous = CHILDREN.with(|c| c.replace(children));
            let node = view(&desc).build();
            if CHILDREN.with(|c| c.replace(previous)).is_some() {
                log::warn!("naflow-js : un layout n'affiche pas `children`");
            }
            node
        }
        Err(message) => {
            log::error!("naflow-js : {message}");
            error_view(&message).build()
        }
    })
}

/// `<Router>` de `@naflow/ui` : la table des routes, dont les écrans sont construits par le
/// JavaScript, et la pile tenue par `naflow-router` (RFC 0006).
fn router(props: &Map<String, Value>) -> Element {
    let entries = |key: &str| -> Vec<(String, u32)> {
        props
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| Some((r.get("path")?.as_str()?.to_string(), r.get("id")?.as_u64()? as u32)))
            .collect()
    };
    let build = || -> Result<naflow::router::Routes, String> {
        // Vérifiée ici plutôt que par `Routes` (qui arrête l'app) : un message à l'écran.
        let check = |list: &[(String, u32)], what: &str| -> Result<(), String> {
            let mut seen: Vec<naflow::router::Pattern> = Vec::new();
            for (path, _) in list {
                let p = naflow::router::Pattern::parse(path).map_err(|e| e.to_string())?;
                if let Some(other) = seen.iter().find(|o| o.same_as(&p)) {
                    return Err(format!("{what} « {} » et « {path} » en conflit : mêmes adresses", other.as_str()));
                }
                seen.push(p);
            }
            Ok(())
        };
        let (pages, layouts) = (entries("pages"), entries("layouts"));
        check(&pages, "routes")?;
        check(&layouts, "layouts")?;
        let mut routes = naflow::router::Routes::new();
        for (path, id) in pages {
            routes = routes.page(&path, move |params| js_screen(id, params_json(&params), None));
        }
        for (path, id) in layouts {
            routes = routes.layout(&path, move |params, children| js_screen(id, params_json(&params), Some(children)));
        }
        if let Some(id) = props.get("notFound").and_then(Value::as_u64) {
            let id = id as u32;
            routes = routes.not_found(move |path| js_screen(id, serde_json::json!({ "pathname": [path] }), None));
        }
        if let Some(initial) = props.get("initial").and_then(Value::as_str) {
            routes = routes.initial(initial);
        }
        Ok(routes)
    };
    match build() {
        Ok(routes) => {
            // Le JavaScript suit l'adresse affichée (`pathname()`), y compris après le retour.
            naflow::reactive::effect(|| engine::location(naflow::router::pathname()));
            naflow::router::router(routes)
        }
        Err(message) => error_element(&message),
    }
}

trait IntoElement {
    fn into_element(self) -> Element;
}

impl IntoElement for AnyView {
    fn into_element(self) -> Element {
        col(self)
    }
}

/// Applique les propriétés connues ; les autres sont signalées une fois dans les journaux.
fn apply(mut el: Element, props: &Map<String, Value>) -> Element {
    for (key, v) in props {
        el = match key.as_str() {
            "content" | "$input" | "key" => el,
            // Lues par le routeur.
            "pages" | "layouts" | "notFound" | "initial" => el,
            // Dimensions et espacements (px logiques).
            "gap" => el.gap(prop(v, as_f32)),
            "padding" => el.padding(prop(v, as_f32)),
            "paddingX" => el.padding_x(prop(v, as_f32)),
            "paddingY" => el.padding_y(prop(v, as_f32)),
            "paddingTop" => el.padding_top(prop(v, as_f32)),
            "paddingBottom" => el.padding_bottom(prop(v, as_f32)),
            "paddingLeft" => el.padding_left(prop(v, as_f32)),
            "paddingRight" => el.padding_right(prop(v, as_f32)),
            "margin" => el.margin(prop(v, as_f32)),
            "marginX" => el.margin_x(prop(v, as_f32)),
            "marginY" => el.margin_y(prop(v, as_f32)),
            "marginTop" => el.margin_top(prop(v, as_f32)),
            "marginBottom" => el.margin_bottom(prop(v, as_f32)),
            "width" => el.width(prop(v, as_f32)),
            "height" => el.height(prop(v, as_f32)),
            "minWidth" => el.min_width(prop(v, as_f32)),
            "minHeight" => el.min_height(prop(v, as_f32)),
            "maxWidth" => el.max_width(prop(v, as_f32)),
            "maxHeight" => el.max_height(prop(v, as_f32)),
            "grow" => el.grow(prop(v, as_f32)),
            "radius" => el.radius(prop(v, as_f32)),
            "opacity" => el.opacity(prop(v, as_f32)),
            "elevation" => el.elevation(prop(v, as_f32)),
            "size" => el.font_size(prop(v, as_f32)),
            // Couleurs.
            "bg" => el.bg(prop(v, as_color)),
            "color" => el.color(prop(v, as_color)),
            // Interrupteurs (littéraux).
            "fill" if is_true(v) => el.fill(),
            "fillWidth" if is_true(v) => el.fill_width(),
            "center" if is_true(v) => el.center(),
            "alignStart" if is_true(v) => el.align_start(),
            "alignCenter" if is_true(v) => el.align_center(),
            "alignEnd" if is_true(v) => el.align_end(),
            "justifyCenter" if is_true(v) => el.justify_center(),
            "justifyBetween" if is_true(v) => el.justify_between(),
            "justifyEnd" if is_true(v) => el.justify_end(),
            "wrap" if is_true(v) => el.wrap(),
            "clip" if is_true(v) => el.clip(),
            "bold" if is_true(v) => el.bold(),
            "semibold" if is_true(v) => el.semibold(),
            "medium" if is_true(v) => el.medium(),
            "textCenter" if is_true(v) => el.text_center(),
            "fill" | "fillWidth" | "center" | "alignStart" | "alignCenter" | "alignEnd" | "justifyCenter"
            | "justifyBetween" | "justifyEnd" | "wrap" | "clip" | "bold" | "semibold" | "medium" | "textCenter" => el,
            "hidden" => el.hidden(prop(v, |v| v.as_bool().unwrap_or(false))),
            "disabled" => el.disabled(prop(v, |v| v.as_bool().unwrap_or(false))),
            "label" => el.label(as_string(v)),
            "placeholder" => el.placeholder(as_string(v)),
            // Événements.
            "onClick" => match cell_id(v, "$cb") {
                Some(id) => el.on_click(move || engine::dispatch(id, None)),
                None => el,
            },
            "onSubmit" => match cell_id(v, "$cb") {
                Some(id) => el.on_submit(move || engine::dispatch(id, None)),
                None => el,
            },
            other => {
                log::warn!("naflow-js : propriété « {other} » inconnue, ignorée");
                el
            }
        };
    }
    el
}

fn error_element(message: &str) -> Element {
    text(format!("⚠ {message}")).color(Color::rgb(0xC2, 0x36, 0x2B)).padding(8.0)
}

/// Écran affiché quand le JavaScript échoue : le message, en clair.
pub(crate) fn error_view(message: &str) -> AnyView {
    let first = message.lines().next().unwrap_or("").to_string();
    let rest: String = message.lines().skip(1).take(8).collect::<Vec<_>>().join("\n");
    col((
        text("Erreur JavaScript").font_size(22.0).bold().color(Color::rgb(0xC2, 0x36, 0x2B)),
        text(first).font_size(16.0),
        text(rest).font_size(12.0).color(Color::rgb(0x60, 0x5E, 0x5A)),
    ))
    .gap(12.0)
    .padding(24.0)
    .fill()
    .any()
}
