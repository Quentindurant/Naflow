//! Accessibilité : ce que TalkBack et VoiceOver lisent ([RFC 0008], [ADR 0020]).
//!
//! Naflow dessine tout lui-même : pour un lecteur d'écran, l'écran n'est qu'une surface.
//! Ce module décrit l'interface sous forme d'un **arbre d'accessibilité** (rôle, libellé,
//! valeur, rectangle, actions) déduit de l'arbre des widgets, puis le convertit au format
//! d'[AccessKit](https://accesskit.dev/), que les adaptateurs de chaque plateforme
//! transmettent au système.
//!
//! Sans rien écrire, les widgets de base sont lus correctement :
//! - `text` → texte ; `button`, `button_tonal` et tout élément avec `on_click` → bouton,
//!   dont le libellé est la suite de ses textes ; `toggle` → interrupteur avec son état ;
//!   `text_input` → champ avec sa valeur ; `scroll` → zone qui défile ;
//! - une `image` sans libellé est décorative : elle n'est pas lue ;
//! - un conteneur sans rôle ni libellé ne se voit pas : ses enfants remontent d'un niveau.
//!
//! Pour préciser : [`Element::accessibility_label`](crate::view::Element::accessibility_label),
//! `accessibility_hint`, `accessibility_hidden` et `role`.
//!
//! [RFC 0008]: https://github.com/Quentindurant/Naflow/blob/main/docs/rfc/0008-accessibilite-lecteurs-d-ecran.md
//! [ADR 0020]: https://github.com/Quentindurant/Naflow/blob/main/docs/adr/0020-accessibilite-accesskit.md

use crate::geom::Rect;
use crate::tree::{with_tree, Kind, NodeId, Tree};
use slotmap::Key;

pub use accesskit;

/// Rôle d'un élément, tel qu'un lecteur d'écran l'annonce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Texte statique.
    Text,
    /// Titre : TalkBack et VoiceOver permettent de passer d'un titre à l'autre.
    Heading,
    /// Bouton : « Valider, bouton ».
    Button,
    /// Lien (ouvre une page ou un écran).
    Link,
    /// Interrupteur, avec son état (« activé », « désactivé »).
    Switch,
    /// Champ de saisie.
    TextInput,
    /// Image (lue seulement si elle a un libellé).
    Image,
    /// Zone qui défile.
    ScrollView,
    /// Groupe d'éléments lus ensemble (un libellé le décrit).
    Group,
}

impl Role {
    /// Le rôle correspondant d'AccessKit.
    pub fn to_accesskit(self) -> accesskit::Role {
        match self {
            Role::Text => accesskit::Role::Label,
            Role::Heading => accesskit::Role::Heading,
            Role::Button => accesskit::Role::Button,
            Role::Link => accesskit::Role::Link,
            Role::Switch => accesskit::Role::Switch,
            Role::TextInput => accesskit::Role::TextInput,
            Role::Image => accesskit::Role::Image,
            Role::ScrollView => accesskit::Role::ScrollView,
            Role::Group => accesskit::Role::Group,
        }
    }

    /// Un rôle « activable » : l'élément se lit d'un bloc (ses textes forment son libellé)
    /// et se déclenche par un double appui.
    fn is_control(self) -> bool {
        matches!(self, Role::Button | Role::Link | Role::Switch)
    }
}

/// Description d'accessibilité posée sur un nœud par l'app (tout est facultatif).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Semantics {
    /// Rôle explicite ; sinon déduit du widget.
    pub role: Option<Role>,
    /// Texte lu ; sinon déduit (textes du bouton, contenu du texte, indication du champ).
    pub label: Option<String>,
    /// Indication lue après le libellé (« Ouvre le profil »).
    pub hint: Option<String>,
    /// Décoratif : ni lu ni atteignable, descendants compris.
    pub hidden: bool,
    /// État d'un interrupteur.
    pub toggled: Option<bool>,
}

/// Un élément de l'arbre d'accessibilité, avec ses enfants dans l'ordre de lecture.
#[derive(Clone, Debug, PartialEq)]
pub struct A11yNode {
    /// Le nœud de l'interface qu'il représente.
    pub id: NodeId,
    pub role: Role,
    pub label: String,
    /// Valeur (texte d'un champ de saisie).
    pub value: Option<String>,
    pub hint: Option<String>,
    pub toggled: Option<bool>,
    /// Peut être activé (double appui) : [`Tree::a11y_click_target`] donne l'action.
    pub clickable: bool,
    /// Désactivé (lui ou un parent).
    pub disabled: bool,
    /// Rectangle à l'écran, en pixels physiques.
    pub bounds: Rect,
    pub children: Vec<A11yNode>,
}

/// L'arbre d'accessibilité d'un écran : ses éléments de premier niveau.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A11yTree {
    pub roots: Vec<A11yNode>,
}

impl A11yTree {
    /// Tous les éléments, dans l'ordre de lecture (parcours en profondeur).
    pub fn flatten(&self) -> Vec<&A11yNode> {
        fn walk<'a>(n: &'a A11yNode, out: &mut Vec<&'a A11yNode>) {
            out.push(n);
            for c in &n.children {
                walk(c, out);
            }
        }
        let mut out = Vec::new();
        for r in &self.roots {
            walk(r, &mut out);
        }
        out
    }

    /// Le premier élément de ce rôle et de ce libellé.
    pub fn find(&self, role: Role, label: &str) -> Option<&A11yNode> {
        self.flatten().into_iter().find(|n| n.role == role && n.label == label)
    }

    /// Ce qu'un lecteur d'écran lirait en parcourant l'écran, un élément par ligne :
    /// « libellé, rôle[, état] ». Pratique dans les tests.
    pub fn speech(&self) -> Vec<String> {
        self.flatten()
            .into_iter()
            .map(|n| {
                let mut s = n.label.clone();
                if let Some(v) = &n.value {
                    s = if s.is_empty() { v.clone() } else { format!("{s} : {v}") };
                }
                let role = match n.role {
                    Role::Text => None,
                    Role::Heading => Some("titre"),
                    Role::Button => Some("bouton"),
                    Role::Link => Some("lien"),
                    Role::Switch => Some("interrupteur"),
                    Role::TextInput => Some("champ"),
                    Role::Image => Some("image"),
                    Role::ScrollView => Some("zone de défilement"),
                    Role::Group => Some("groupe"),
                };
                if let Some(r) = role {
                    s = if s.is_empty() { r.to_string() } else { format!("{s}, {r}") };
                }
                match n.toggled {
                    Some(true) => s.push_str(", activé"),
                    Some(false) => s.push_str(", désactivé"),
                    None => {}
                }
                if n.disabled {
                    s.push_str(", désactivé");
                }
                s
            })
            .collect()
    }
}

/// Identifiant AccessKit de la racine (la fenêtre) : jamais celui d'un nœud, car les
/// identifiants d'un `SlotMap` ont une version impaire, donc ne valent jamais 0.
pub const ROOT_ID: accesskit::NodeId = accesskit::NodeId(0);

/// Identifiant AccessKit stable d'un nœud de l'interface.
pub fn accesskit_id(id: NodeId) -> accesskit::NodeId {
    accesskit::NodeId(id.data().as_ffi())
}

/// Le nœud de l'interface d'un identifiant AccessKit (`None` pour la racine ou un
/// identifiant inconnu).
pub fn node_id(id: accesskit::NodeId) -> Option<NodeId> {
    (id != ROOT_ID).then(|| slotmap::KeyData::from_ffi(id.0).into())
}

/// Exécute une action demandée par un lecteur d'écran, sur le thread de l'interface :
/// `Click` appelle le gestionnaire d'appui (ou donne le focus à un champ), `Focus` donne le
/// focus à un champ. Ignorée (`false`) si l'élément, ou un parent, est désactivé, comme un
/// appui au doigt. Les adaptateurs y arrivent par la file de l'ADR 0014
/// ([`crate::ui::UiHandle::post`]).
pub fn perform(target: NodeId, action: accesskit::Action) -> bool {
    use accesskit::Action;
    let click = with_tree(|t| {
        if !t.nodes.contains_key(target) || t.ancestors(target).iter().any(|a| t.nodes[*a].visual.disabled) {
            return None;
        }
        let n = &t.nodes[target];
        match (action, &n.kind) {
            (Action::Click | Action::Focus, Kind::Input(_)) => {
                t.focused = Some(target);
                t.needs_paint = true;
                Some(None)
            }
            (Action::Click, _) => n.handlers.on_click.clone().map(Some),
            _ => None,
        }
    });
    match click {
        Some(Some(c)) => {
            naflow_reactive::batch(|| c());
            with_tree(|t| t.needs_paint = true);
            true
        }
        Some(None) => true,
        None => false,
    }
}

impl Tree {
    /// Rôle effectif d'un nœud : explicite, sinon déduit du widget.
    fn a11y_role(&self, id: NodeId) -> Option<Role> {
        let n = &self.nodes[id];
        if let Some(r) = n.a11y.role {
            return Some(r);
        }
        Some(match n.kind {
            Kind::Text(_) => Role::Text,
            Kind::Input(_) => Role::TextInput,
            Kind::Image(_) => Role::Image,
            Kind::Container if n.handlers.on_click.is_some() => Role::Button,
            Kind::Container if n.scroll.is_some() => Role::ScrollView,
            Kind::Container => return None,
        })
    }

    /// Textes visibles d'un sous-arbre, dans l'ordre, séparés par une espace (libellé d'un
    /// bouton déduit de son contenu). Les libellés explicites des descendants priment.
    fn a11y_merged_text(&self, id: NodeId, out: &mut Vec<String>) {
        let n = &self.nodes[id];
        if n.a11y.hidden {
            return;
        }
        if let Some(l) = &n.a11y.label {
            out.push(l.clone());
            return;
        }
        if let Kind::Text(l) = &n.kind {
            let t = l.text.trim();
            if !t.is_empty() {
                out.push(t.to_string());
            }
        }
        for &c in &n.children {
            self.a11y_merged_text(c, out);
        }
    }

    fn a11y_visit(&self, id: NodeId, disabled: bool, out: &mut Vec<A11yNode>) {
        let n = &self.nodes[id];
        if n.a11y.hidden {
            return;
        }
        let disabled = disabled || n.visual.disabled;
        let Some(role) = self.a11y_role(id) else {
            // Conteneur transparent : ses enfants remontent d'un niveau.
            for &c in &n.children {
                self.a11y_visit(c, disabled, out);
            }
            return;
        };
        let mut value = None;
        let label = match (&n.a11y.label, &n.kind) {
            (Some(l), _) => l.clone(),
            (None, Kind::Text(l)) => l.text.trim().to_string(),
            (None, Kind::Input(inp)) => inp.placeholder.clone(),
            (None, _) if role.is_control() || role == Role::Heading => {
                let mut parts = Vec::new();
                for &c in &n.children {
                    self.a11y_merged_text(c, &mut parts);
                }
                parts.join(" ")
            }
            (None, _) => String::new(),
        };
        if let Kind::Input(inp) = &n.kind {
            value = Some(inp.value.try_with(|v| v.clone()).unwrap_or_default());
        }
        // Rien à lire : un texte vide, une image décorative, un groupe sans libellé.
        let empty = label.is_empty() && value.is_none();
        if empty && matches!(role, Role::Text | Role::Image) {
            return;
        }
        if empty && role == Role::Group {
            for &c in &n.children {
                self.a11y_visit(c, disabled, out);
            }
            return;
        }
        let mut children = Vec::new();
        // Un contrôle se lit d'un bloc : ses textes sont déjà dans son libellé.
        if !role.is_control() && role != Role::Heading {
            for &c in &n.children {
                self.a11y_visit(c, disabled, &mut children);
            }
        }
        out.push(A11yNode {
            id,
            role,
            label,
            value,
            hint: n.a11y.hint.clone(),
            toggled: n.a11y.toggled,
            clickable: !disabled && (n.handlers.on_click.is_some() || matches!(n.kind, Kind::Input(_))),
            disabled,
            bounds: n.painted,
            children,
        });
    }

    /// L'arbre d'accessibilité de l'écran actuel (après la mise en page et la peinture :
    /// les rectangles sont ceux de la dernière frame).
    pub fn accessibility_tree(&self) -> A11yTree {
        let mut roots = Vec::new();
        if let Some(root) = self.root {
            self.a11y_visit(root, false, &mut roots);
        }
        A11yTree { roots }
    }

    /// La mise à jour complète au format d'AccessKit : une racine « fenêtre » de la taille
    /// de l'écran, et un nœud par élément. `focus` est le champ de saisie actif, s'il est
    /// dans l'arbre.
    pub fn accesskit_update(&self) -> accesskit::TreeUpdate {
        let tree = self.accessibility_tree();
        let mut nodes = Vec::new();
        let mut root = accesskit::Node::new(accesskit::Role::Window);
        root.set_bounds(accesskit::Rect::new(
            0.0,
            0.0,
            f64::from(self.viewport.w * self.scale),
            f64::from(self.viewport.h * self.scale),
        ));
        root.set_children(tree.roots.iter().map(|n| accesskit_id(n.id)).collect::<Vec<_>>());
        let mut focus = ROOT_ID;
        fn convert(
            n: &A11yNode,
            focused: Option<NodeId>,
            focus: &mut accesskit::NodeId,
            out: &mut Vec<(accesskit::NodeId, accesskit::Node)>,
        ) {
            let mut a = accesskit::Node::new(n.role.to_accesskit());
            if !n.label.is_empty() {
                a.set_label(n.label.as_str());
            }
            if let Some(v) = &n.value {
                a.set_value(v.as_str());
            }
            if let Some(h) = &n.hint {
                a.set_description(h.as_str());
            }
            if let Some(t) = n.toggled {
                a.set_toggled(if t { accesskit::Toggled::True } else { accesskit::Toggled::False });
            }
            if n.disabled {
                a.set_disabled();
            }
            if n.clickable {
                a.add_action(accesskit::Action::Click);
            }
            if n.role == Role::TextInput && !n.disabled {
                a.add_action(accesskit::Action::Focus);
            }
            let b = n.bounds;
            a.set_bounds(accesskit::Rect::new(
                f64::from(b.x),
                f64::from(b.y),
                f64::from(b.x + b.w),
                f64::from(b.y + b.h),
            ));
            a.set_children(n.children.iter().map(|c| accesskit_id(c.id)).collect::<Vec<_>>());
            if focused == Some(n.id) {
                *focus = accesskit_id(n.id);
            }
            out.push((accesskit_id(n.id), a));
            for c in &n.children {
                convert(c, focused, focus, out);
            }
        }
        for n in &tree.roots {
            convert(n, self.focused, &mut focus, &mut nodes);
        }
        nodes.insert(0, (ROOT_ID, root));
        let mut info = accesskit::TreeInfo::new(ROOT_ID);
        info.toolkit_name = Some("Naflow".into());
        info.toolkit_version = Some(env!("CARGO_PKG_VERSION").into());
        accesskit::TreeUpdate { nodes, tree: Some(info), tree_id: accesskit::TreeId::ROOT, focus }
    }
}
