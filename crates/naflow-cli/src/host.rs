//! Tout ce que la CLI demande à la machine (variables, fichiers, programmes), derrière un
//! trait : les tests utilisent une machine simulée, sans SDK Android ni téléphone.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Système d'exploitation de la machine de développement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux.
    Linux,
    /// macOS.
    Macos,
    /// Windows.
    Windows,
}

impl Os {
    /// Celui de cette machine.
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::Macos
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// Une commande à lancer : programme, arguments, dossier et variables d'environnement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    /// Programme (`cargo`, `adb`…).
    pub program: String,
    /// Arguments.
    pub args: Vec<String>,
    /// Dossier de travail.
    pub cwd: Option<PathBuf>,
    /// Variables d'environnement ajoutées.
    pub env: Vec<(String, String)>,
}

impl CommandSpec {
    /// Nouvelle commande.
    pub fn new(program: impl Into<String>, args: &[&str]) -> Self {
        CommandSpec {
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
            cwd: None,
            env: Vec::new(),
        }
    }

    /// Dans ce dossier.
    pub fn in_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.cwd = Some(dir.into());
        self
    }

    /// Avec cette variable d'environnement.
    pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    /// La ligne de commande, pour l'afficher.
    pub fn display(&self) -> String {
        let quote = |a: &String| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() };
        std::iter::once(&self.program).chain(&self.args).map(quote).collect::<Vec<_>>().join(" ")
    }
}

/// Ce que la CLI peut demander à la machine.
pub trait Host {
    /// Variable d'environnement (non vide).
    fn env(&self, key: &str) -> Option<String>;
    /// Dossier personnel de l'utilisateur.
    fn home(&self) -> Option<PathBuf>;
    /// Système d'exploitation.
    fn os(&self) -> Os;
    /// Le chemin existe et est un dossier.
    fn is_dir(&self, path: &Path) -> bool;
    /// Le chemin existe et est un fichier.
    fn is_file(&self, path: &Path) -> bool;
    /// Noms des entrées d'un dossier (vide s'il n'existe pas).
    fn list_dir(&self, path: &Path) -> Vec<String>;
    /// Lance un programme sans rien afficher ; renvoie sa sortie standard s'il réussit.
    fn capture(&self, program: &str, args: &[&str]) -> Option<String>;
    /// Lance une commande en affichant sa sortie ; renvoie `true` si elle a réussi.
    fn run(&self, command: &CommandSpec) -> std::io::Result<bool>;
}

/// La vraie machine.
pub struct RealHost;

impl Host for RealHost {
    fn env(&self, key: &str) -> Option<String> {
        std::env::var(key).ok().filter(|v| !v.trim().is_empty())
    }

    fn home(&self) -> Option<PathBuf> {
        self.env("HOME").or_else(|| self.env("USERPROFILE")).map(PathBuf::from)
    }

    fn os(&self) -> Os {
        Os::current()
    }

    fn is_dir(&self, path: &Path) -> bool {
        path.is_dir()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn list_dir(&self, path: &Path) -> Vec<String> {
        std::fs::read_dir(path)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
            })
            .unwrap_or_default()
    }

    fn capture(&self, program: &str, args: &[&str]) -> Option<String> {
        let output = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
        output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
    }

    fn run(&self, command: &CommandSpec) -> std::io::Result<bool> {
        let mut cmd = Command::new(&command.program);
        cmd.args(&command.args);
        if let Some(dir) = &command.cwd {
            cmd.current_dir(dir);
        }
        for (k, v) in &command.env {
            cmd.env(k, v);
        }
        Ok(cmd.status()?.success())
    }
}

#[cfg(test)]
pub(crate) mod fake {
    //! Machine simulée pour les tests.

    use super::*;
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};

    #[derive(Default)]
    pub struct FakeHost {
        pub env: BTreeMap<String, String>,
        pub home: Option<PathBuf>,
        pub os: Option<Os>,
        pub dirs: BTreeSet<PathBuf>,
        pub files: BTreeSet<PathBuf>,
        pub outputs: BTreeMap<String, String>,
        pub ran: RefCell<Vec<CommandSpec>>,
        pub fail: BTreeSet<String>,
    }

    impl FakeHost {
        pub fn new() -> Self {
            FakeHost { home: Some(PathBuf::from("/home/dev")), os: Some(Os::Linux), ..Default::default() }
        }

        pub fn dir(mut self, path: &str) -> Self {
            let mut p = PathBuf::from(path);
            loop {
                self.dirs.insert(p.clone());
                if !p.pop() || p.as_os_str().is_empty() {
                    break;
                }
            }
            self
        }

        pub fn file(mut self, path: &str) -> Self {
            let p = PathBuf::from(path);
            if let Some(parent) = p.parent() {
                self = self.dir(&parent.to_string_lossy());
            }
            self.files.insert(p);
            self
        }

        pub fn env(mut self, key: &str, value: &str) -> Self {
            self.env.insert(key.into(), value.into());
            self
        }

        /// Sortie de `programme arg1 arg2…` (clé : la ligne complète).
        pub fn output(mut self, line: &str, stdout: &str) -> Self {
            self.outputs.insert(line.into(), stdout.into());
            self
        }
    }

    impl Host for FakeHost {
        fn env(&self, key: &str) -> Option<String> {
            self.env.get(key).cloned()
        }
        fn home(&self) -> Option<PathBuf> {
            self.home.clone()
        }
        fn os(&self) -> Os {
            self.os.unwrap_or(Os::Linux)
        }
        fn is_dir(&self, path: &Path) -> bool {
            self.dirs.contains(path)
        }
        fn is_file(&self, path: &Path) -> bool {
            self.files.contains(path)
        }
        fn list_dir(&self, path: &Path) -> Vec<String> {
            self.dirs
                .iter()
                .chain(&self.files)
                .filter(|p| p.parent() == Some(path))
                .filter_map(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .collect()
        }
        fn capture(&self, program: &str, args: &[&str]) -> Option<String> {
            let line = std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
            self.outputs.get(&line).cloned()
        }
        fn run(&self, command: &CommandSpec) -> std::io::Result<bool> {
            self.ran.borrow_mut().push(command.clone());
            Ok(!self.fail.contains(&command.program))
        }
    }
}
