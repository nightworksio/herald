//! The files a config names, as the host reads them, and where they may lie:
//! beside the config, or in a directory `[files] allowed` names inside what
//! the host lets a config reach (ADR-0092 decision 8).

use std::cell::Cell;
use std::path::{Component, Path};

use lunarlight_files::{Below, Separators};

/// The variable listing the directories, each absolute and joined as the
/// host's `PATH` joins its own, that a config's `[files] allowed` may name
/// on this host.
pub const FILES_ALLOWED: &str = "HERALD_FILES_ALLOWED";

/// What a host lets a config's `[files] allowed` name: the directories,
/// every link followed, a directory it lists must lie inside, and where the
/// host took them from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reach {
    /// The directories [`FILES_ALLOWED`] lists.
    Listed(Vec<String>),
    /// The config's own directory alone, where [`FILES_ALLOWED`] is not set.
    Beside(String),
    /// None: the host reads files by name, not by path.
    Named,
}

impl Reach {
    /// Whether `directory`, every link followed, lies inside a directory of
    /// the reach, step by step: `/workspace` is not inside `/work`.
    #[must_use]
    pub fn holds(&self, directory: &str) -> bool {
        let directory = Path::new(directory);
        let inside = |bound: &String| {
            let bound = Path::new(bound);
            bound.is_absolute() && directory.starts_with(bound)
        };
        match self {
            Self::Listed(listed) => listed.iter().any(inside),
            Self::Beside(own) => inside(own),
            Self::Named => false,
        }
    }

    /// Why a directory that does not lie inside the reach is refused,
    /// naming no directory.
    #[must_use]
    pub fn refusal(&self) -> String {
        match self {
            Self::Listed(_) => {
                format!("lies inside no directory {FILES_ALLOWED} lists on this host")
            }
            Self::Beside(_) => format!(
                "lies outside the config's own directory, and {FILES_ALLOWED}, which lists more, is not set on this host"
            ),
            Self::Named => "cannot be reached: this host reads files by name".to_owned(),
        }
    }

    /// What the reach is and where the host took it from.
    #[must_use]
    pub fn said(&self) -> String {
        match self {
            Self::Listed(listed) => format!(
                "[files] allowed may name directories inside those {FILES_ALLOWED} lists on this host: {}",
                listed.join(", ")
            ),
            Self::Beside(own) => format!(
                "[files] allowed may name directories inside the config's own, {own}, alone: {FILES_ALLOWED} is not set on this host"
            ),
            Self::Named => {
                "[files] allowed may name no directory: this host reads files by name".to_owned()
            }
        }
    }
}

/// A directory `[files] allowed` lists: as written, and as the host
/// resolved it, every link followed, once it found it inside its reach.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allowed {
    /// As `herald.toml` writes it.
    pub written: String,
    /// As the host resolved it.
    pub resolved: String,
}

/// The directory a file the config names must lie in, every link followed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Within<'a> {
    /// The config's own directory.
    Beside,
    /// A directory `[files] allowed` names, as the host resolved it.
    Allowed(&'a str),
}

impl Within<'_> {
    /// Where `path`, as the config names it, may be read from: beside the
    /// config where it is a relative path Lunarlight's [`Below`] reads as
    /// one below the config's directory, or that directory itself, parted
    /// as this platform parts a path ([`Separators::PLATFORM`]); or the
    /// directory of `allowed`, as written or as resolved, that holds it
    /// where it is absolute.
    ///
    /// # Errors
    ///
    /// [`Astray::Outside`] where it steps up with `..`, is empty or lies in
    /// no such directory, and [`Astray::Unread`] where [`Below`] refuses it
    /// for another reason: a `\` where only `/` parts a path, or a drive
    /// such as `C:` that starts a path at a root.
    pub fn of<'a>(path: &str, allowed: &'a [Allowed]) -> Result<Within<'a>, Astray> {
        Self::parted(path, allowed, Separators::PLATFORM)
    }

    /// [`Within::of`], with a relative path parted by `separators`.
    fn parted<'a>(
        path: &str,
        allowed: &'a [Allowed],
        separators: Separators,
    ) -> Result<Within<'a>, Astray> {
        let named = Path::new(path);
        if !named.is_absolute() {
            return match Below::or_root(path, separators) {
                Ok(_) => Ok(Within::Beside),
                Err(why) if matches!(why.kind(), "parent" | "empty") => Err(Astray::Outside),
                Err(why) => Err(Astray::Unread(why)),
            };
        }
        if named.components().any(|step| step == Component::ParentDir) {
            return Err(Astray::Outside);
        }
        allowed
            .iter()
            .find(|directory| {
                named.starts_with(&directory.written) || named.starts_with(&directory.resolved)
            })
            .map(|directory| Within::Allowed(directory.resolved.as_str()))
            .ok_or(Astray::Outside)
    }
}

/// Why a path the config names is read from nowhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Astray {
    /// It lies outside the config's directory and every directory
    /// `[files] allowed` names.
    Outside,
    /// It is relative and names no file below the config's directory, as
    /// Lunarlight's error says why.
    Unread(lunarlight_files::Error),
}

/// Why a host read no file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// Its links lead outside the directory it must lie in.
    Outside,
    /// It could not be read, and why.
    Failed(String),
}

/// How a host reads the files a config names: a template's, a member
/// list's, a block list's and a CA file through `read`, and a local preset
/// through `read_inside`; and the variables it reads through `variable`.
pub trait Files {
    /// The text of the file at `path`, as the config names it, where it is
    /// a file inside `within` and, where `within` is a directory
    /// `[files] allowed` names, inside [`Files::reach`], each judged as the
    /// file is read, every link followed.
    ///
    /// # Errors
    ///
    /// Where its links lead outside `within`, or why it could not be read.
    fn read(&self, path: &str, within: Within<'_>) -> Result<String, Unread>;

    /// The text of the file at `path` where, every link followed, it is a
    /// file inside the config's directory (ADR-0092 decision 4).
    ///
    /// # Errors
    ///
    /// Why the file could not be read, or where it leads outside the
    /// config's directory.
    fn read_inside(&self, path: &str) -> Result<String, String>;

    /// What this host lets `[files] allowed` name.
    fn reach(&self) -> Reach {
        Reach::Named
    }

    /// The directory at the path given, every link followed, where it is
    /// one.
    fn resolved(&self, _directory: &str) -> Option<String> {
        None
    }

    /// The value of the variable `name` in this host's environment, which
    /// the config reads where it writes `{ env = "NAME" }` (ADR-0006),
    /// where it is set.
    fn variable(&self, _name: &str) -> Option<String> {
        None
    }
}

/// How the config `config` reads each file it names: through `files`
/// where it lies beside the config or in a directory of `allowed`, else
/// refused, every link followed, saying why and never a word of what it
/// holds. `named` is set where `allowed` lists a directory, and as each
/// file is read (ADR-0092 decision 8).
pub(crate) fn contained<'a>(
    files: &'a dyn Files,
    config: &'a str,
    allowed: Vec<Allowed>,
    named: &'a Cell<bool>,
) -> impl Fn(&str) -> Result<String, String> + 'a {
    named.set(named.get() || !allowed.is_empty());
    move |path| {
        named.set(true);
        let outside = || {
            format!(
                "it lies outside the directory of {config} and every directory [files] allowed names; move it beside {config}, or name its directory in [files] allowed"
            )
        };
        let within = Within::of(path, &allowed).map_err(|astray| match astray {
            Astray::Outside => outside(),
            Astray::Unread(why) => why.to_string(),
        })?;
        files.read(path, within).map_err(|unread| match unread {
            Unread::Outside => outside(),
            Unread::Failed(why) => why,
        })
    }
}

/// What a host that reads files through one function says of a local
/// preset, whose links it cannot follow.
pub const UNCONTAINED: &str = "this host cannot tell where a file's links lead, so it reads no local preset; run herald's native binary, or write the preset's tables into herald.toml";

impl<F: Fn(&str) -> Result<String, String>> Files for F {
    fn read(&self, path: &str, _: Within<'_>) -> Result<String, Unread> {
        self(path).map_err(Unread::Failed)
    }

    fn read_inside(&self, _: &str) -> Result<String, String> {
        Err(UNCONTAINED.to_owned())
    }
}

#[cfg(test)]
mod tests;
