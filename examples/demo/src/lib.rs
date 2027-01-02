//! Application de démonstration Naflow : compteur, animations, tâches, liste géante et
//! détail d'un élément (routeur).

use naflow::prelude::*;
use naflow::router::{back, depth, navigate, pathname, router, Routes};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Accueil,
    Taches,
    Liste,
}

#[derive(Clone)]
pub struct Todo {
    pub id: u32,
    pub title: String,
    pub done: Signal<bool>,
}

const MUTED: Color = theme::ON_SURFACE_MUTED;

pub fn app() -> impl View {
    let tab = signal(Tab::Accueil);

    // L'état des tâches vit ici : il survit aux changements d'onglet.
    let next_id = signal(4u32);
    let todos = signal(vec![
        Todo { id: 1, title: "Essayer Naflow sur Android".into(), done: signal(true) },
        Todo { id: 2, title: "Compiler pour iOS".into(), done: signal(false) },
        Todo { id: 3, title: "Publier sur les stores".into(), done: signal(false) },
    ]);

    // Bouton retour d'Android : depuis un autre onglet, on revient à l'accueil ; depuis
    // l'accueil, l'app se ferme (comportement par défaut).
    on_back(move || {
        let ailleurs = tab.get_untracked() != Tab::Accueil;
        if ailleurs {
            tab.set(Tab::Accueil);
        }
        ailleurs
    });

    // Le fond va jusqu'aux bords ; le contenu évite la barre d'état et la navigation.
    safe_area(col((
        header(),
        col(dynamic(move || match tab.get() {
            Tab::Accueil => accueil().any(),
            Tab::Taches => taches(todos, next_id).any(),
            Tab::Liste => liste().any(),
        }))
        .grow(1.0),
        tab_bar(tab),
    )))
    .bg(theme::SURFACE)
}

fn header() -> Element {
    row((
        col((
            text("Naflow 🦀").font_size(28.0).bold(),
            text(format!("Mobile, natif, en Rust · v{}", naflow::VERSION)).font_size(14.0).color(MUTED),
        ))
        .gap(2.0),
        spacer(),
        row(text("60 FPS").font_size(12.0).semibold().color(theme::SUCCESS))
            .padding_xy(10.0, 6.0)
            .radius(999.0)
            .bg(Color::hex(0xE3F4E8)),
    ))
    .padding_x(20.0)
    .padding_top(28.0)
    .padding_bottom(12.0)
}

fn tab_bar(tab: Signal<Tab>) -> Element {
    let item = move |t: Tab, icon: &'static str, label: &'static str| {
        let selected = move || tab.get() == t;
        col((
            row(text(icon).font_size(18.0).accessibility_hidden())
                .justify_center()
                .width(56.0)
                .height(30.0)
                .radius(15.0)
                .bg(move || if selected() { theme::PRIMARY_CONTAINER } else { Color::TRANSPARENT }),
            text(label)
                .font_size(12.0)
                .color(move || if selected() { theme::ON_PRIMARY_CONTAINER } else { MUTED })
                .weight(FontWeight::SemiBold),
        ))
        .align_center()
        .gap(4.0)
        .grow(1.0)
        .padding_y(10.0)
        .pressed_opacity(0.6)
        .label(label)
        .on_click(move || tab.set(t))
    };
    row((item(Tab::Accueil, "🏠", "Accueil"), item(Tab::Taches, "✅", "Tâches"), item(Tab::Liste, "📜", "Liste")))
        .bg(Color::WHITE)
        .border(0.0, theme::OUTLINE)
        .padding_bottom(8.0)
        .elevation(3.0)
}

fn section_title(t: &'static str) -> Element {
    text(t).font_size(13.0).semibold().color(MUTED).role(Role::Heading)
}

// ---------------------------------------------------------------- Accueil

fn accueil() -> Element {
    let count = signal(0i32);
    let on = signal(false);
    let x = animated(move || if on.get() { 1.0f32 } else { 0.0 }, Transition::bouncy());
    let bg = animated(move || if on.get() { Color::hex(0xFF8A65) } else { theme::PRIMARY }, Transition::ease(0.3));

    scroll(
        col((
            card((
                section_title("COMPTEUR RÉACTIF"),
                text(move || count.get().to_string())
                    .font_size(64.0)
                    .bold()
                    .color(move || if count.get() < 0 { theme::DANGER } else { theme::ON_SURFACE })
                    .label("compteur")
                    .self_center(),
                row((
                    button_tonal("−")
                        .grow(1.0)
                        .label("moins")
                        .accessibility_label("Diminuer")
                        .on_click(move || count.update(|c| *c -= 1)),
                    button("+")
                        .grow(1.0)
                        .label("plus")
                        .accessibility_label("Augmenter")
                        .on_click(move || count.update(|c| *c += 1)),
                ))
                .gap(12.0),
                text(move || match count.get() {
                    0 => "Touchez + pour commencer".to_string(),
                    n if n.abs() == 1 => format!("{n} appui"),
                    n => format!("{n} appuis"),
                })
                .font_size(14.0)
                .color(MUTED)
                .self_center(),
            ))
            .gap(12.0),
            card((
                section_title("ANIMATIONS PHYSIQUES"),
                row((
                    // Le texte nomme l'interrupteur : lu une seule fois, avec son état.
                    text("Ressort rebondissant").medium().grow(1.0).accessibility_hidden(),
                    toggle(on).label("toggle").accessibility_label("Ressort rebondissant"),
                ))
                .gap(12.0),
                col(el()
                    .size(56.0, 56.0)
                    .radius(move || 28.0 * x.get() + 12.0 * (1.0 - x.get()))
                    .bg(bg)
                    .elevation(4.0)
                    .translate_x(move || x.get() * 220.0)
                    .scale(move || 0.8 + 0.4 * x.get()))
                .height(72.0)
                .justify_center()
                .padding_x(8.0),
            ))
            .gap(14.0),
            card((
                section_title("SOUS LE CAPOT"),
                feature("⚡", "Rendu GPU", "Vulkan · Metal · DX12 · GLES — 1 draw call par frame"),
                feature("🎯", "Réactivité fine", "Signaux : seul le texte qui change est mis à jour"),
                feature("📐", "Flexbox", "Le même modèle de layout que React Native"),
                feature("🦀", "Zéro runtime", "Pas de JS, pas de VM, pas de ramasse-miettes"),
            ))
            .gap(14.0),
        ))
        .gap(16.0)
        .padding_x(16.0)
        .padding_y(8.0),
    )
    .grow(1.0)
}

fn feature(icon: &'static str, title: &'static str, desc: &'static str) -> Element {
    row((
        row(text(icon).font_size(20.0).accessibility_hidden())
            .justify_center()
            .size(44.0, 44.0)
            .radius(12.0)
            .bg(theme::PRIMARY_CONTAINER),
        col((text(title).semibold(), text(desc).font_size(13.0).color(MUTED))).gap(2.0).grow(1.0).shrink(1.0),
    ))
    .gap(12.0)
}

// ---------------------------------------------------------------- Tâches

fn taches(todos: Signal<Vec<Todo>>, next_id: Signal<u32>) -> Element {
    let draft = signal(String::new());
    let add = move || {
        let title = draft.get_untracked().trim().to_string();
        if title.is_empty() {
            return;
        }
        let id = next_id.get_untracked();
        next_id.set(id + 1);
        todos.update(|v| v.push(Todo { id, title, done: signal(false) }));
        draft.set(String::new());
    };
    let remaining = memo(move || todos.with(|v| v.iter().filter(|t| !t.done.get()).count()));

    col((
        row((
            text_input(draft).placeholder("Nouvelle tâche…").grow(1.0).label("saisie").on_submit(add),
            button("Ajouter").label("ajouter").on_click(add),
        ))
        .gap(10.0)
        .padding_x(16.0),
        text(move || match remaining.get() {
            0 => "Tout est fait 🎉".to_string(),
            1 => "1 tâche restante".to_string(),
            n => format!("{n} tâches restantes"),
        })
        .font_size(13.0)
        .color(MUTED)
        .padding_x(20.0),
        scroll(
            for_each(move || todos.get(), |t| t.id, move |t| todo_row(t, todos))
                .gap(10.0)
                .padding_x(16.0)
                .padding_bottom(16.0),
        )
        .grow(1.0),
    ))
    .gap(12.0)
    .padding_top(8.0)
    .grow(1.0)
}

fn todo_row(t: Todo, todos: Signal<Vec<Todo>>) -> Element {
    let done = t.done;
    let id = t.id;
    let check = animated(move || if done.get() { 1.0f32 } else { 0.0 }, Transition::spring());
    row((
        row(text("✓").font_size(14.0).bold().color(Color::WHITE).opacity(check))
            .justify_center()
            .size(26.0, 26.0)
            .radius(13.0)
            .border(2.0, move || theme::OUTLINE.lerp(theme::PRIMARY, check.get()))
            .bg(move || theme::PRIMARY.with_alpha(check.get())),
        text(t.title.clone()).grow(1.0).shrink(1.0).color(move || if done.get() { MUTED } else { theme::ON_SURFACE }),
        row(text("✕").font_size(14.0).color(MUTED))
            .justify_center()
            .size(32.0, 32.0)
            .radius(16.0)
            .pressed_bg(Color::hex(0xF1EEF6))
            .label(format!("suppr-{id}"))
            .on_click(move || todos.update(|v| v.retain(|t| t.id != id))),
    ))
    .gap(12.0)
    .padding_xy(14.0, 12.0)
    .radius(16.0)
    .bg(Color::WHITE)
    .pressed_bg(Color::hex(0xF6F3FB))
    .pressed_scale(0.98)
    .elevation(1.0)
    .label(format!("todo-{id}"))
    .on_click(move || done.update(|d| *d = !*d))
}

// ---------------------------------------------------------------- Liste géante

const PALETTE: [u32; 6] = [0x6750A4, 0x1E88E5, 0x00897B, 0xF4511E, 0xD81B60, 0x7CB342];

/// L'onglet « Liste » : la liste géante et le détail d'un élément, deux écrans d'un
/// routeur. La barre du haut est un layout : elle reste affichée d'un écran à l'autre.
fn liste() -> Element {
    router(
        Routes::new()
            .layout("/", |_, children| col((barre_liste(), children)))
            .page("/", |_| liste_elements())
            .page("/elements/[n]", |p| detail(p.get("n").and_then(|n| n.parse::<usize>().ok()))),
    )
}

fn barre_liste() -> Element {
    row((
        show(
            || depth() > 1,
            || {
                text("‹ Liste").semibold().color(theme::PRIMARY).pressed_opacity(0.6).label("retour").on_click(|| {
                    back();
                })
            },
        ),
        spacer(),
        text(|| format!("Adresse : {}", pathname())).font_size(12.0).color(MUTED),
    ))
    .padding_x(20.0)
    .height(24.0)
    .align_center()
}

/// Le détail d'un élément. Le numéro vient de l'adresse : il est validé ici.
fn detail(n: Option<usize>) -> Element {
    let Some(n) = n.filter(|n| (1..=100_000).contains(n)) else {
        return col(text("Élément inconnu").font_size(22.0).bold()).padding(24.0);
    };
    let i = n - 1;
    let c = Color::hex(PALETTE[i % PALETTE.len()]);
    let initial = ((b'A' + (i % 26) as u8) as char).to_string();
    col((
        row(text(initial).font_size(40.0).bold().color(Color::WHITE))
            .justify_center()
            .size(96.0, 96.0)
            .radius(48.0)
            .bg(c),
        text(format!("Élément n°{n}")).font_size(26.0).bold(),
        text(format!("Index {i} · ouvert par le routeur")).font_size(14.0).color(MUTED),
        col((
            text("Ce qui s'est passé").semibold(),
            text("La liste est restée construite, masquée : au retour, elle reprend à la même position.")
                .font_size(14.0)
                .color(MUTED),
            text("Bouton retour du téléphone ou « ‹ Liste » : l'écran se ferme.").font_size(14.0).color(MUTED),
        ))
        .gap(6.0)
        .padding(16.0)
        .radius(16.0)
        .bg(Color::WHITE)
        .fill_width(),
    ))
    .gap(12.0)
    .padding(20.0)
    .align_center()
}

fn liste_elements() -> Element {
    col((
        text("100 000 éléments · seules les lignes visibles existent").font_size(13.0).color(MUTED).padding_x(20.0),
        virtual_list(
            || 100_000,
            72.0,
            |i| {
                let c = Color::hex(PALETTE[i % PALETTE.len()]);
                let initial = ((b'A' + (i % 26) as u8) as char).to_string();
                row((
                    row(text(initial).bold().color(Color::WHITE)).justify_center().size(44.0, 44.0).radius(22.0).bg(c),
                    col((
                        text(format!("Élément n°{}", i + 1)).semibold(),
                        text(format!("Créé à la demande · index {i}")).font_size(13.0).color(MUTED),
                    ))
                    .gap(2.0)
                    .grow(1.0),
                    text("›").font_size(22.0).color(MUTED),
                ))
                .gap(14.0)
                .padding_x(16.0)
                .margin_x(12.0)
                .margin_y(4.0)
                .grow(1.0)
                .radius(16.0)
                .bg(Color::WHITE)
                .pressed_bg(Color::hex(0xF6F3FB))
                .label(format!("element-{}", i + 1))
                .on_click(move || navigate(&format!("/elements/{}", i + 1)))
            },
        )
        .label("liste")
        .grow(1.0),
    ))
    .gap(8.0)
    .padding_top(8.0)
    .grow(1.0)
}

naflow::main!(app, "Naflow Démo");
