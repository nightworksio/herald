//! The files a config names, read from beside it or from the directories
//! this host lets it name.

use std::collections::BTreeMap;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use herald_config::{FILES_ALLOWED, Reach, Unread, Within};
use same_file::Handle;

use crate::var;

/// The files a config in `directory` names, each read from beside it or
/// from a directory `[files] allowed` names within `reach`, and the
/// variables it reads from `vars`.
pub(crate) struct Beside<'a> {
    directory: &'a Path,
    own: Option<PathBuf>,
    reach: Reach,
    vars: &'a BTreeMap<String, String>,
}

impl<'a> Beside<'a> {
    /// The files a config in `directory` names, on a host whose environment
    /// is `vars`.
    ///
    /// # Errors
    ///
    /// Where [`FILES_ALLOWED`] lists a directory that is not absolute or
    /// not one on this host, naming none of it.
    pub(crate) fn new(
        directory: &'a Path,
        vars: &'a BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let own = canonical(dotted(directory));
        let reach = match var(vars, FILES_ALLOWED) {
            Some(listed) => Reach::Listed(
                std::env::split_paths(listed)
                    .map(|listed| {
                        listed
                            .is_absolute()
                            .then(|| canonical(&listed))
                            .flatten()
                            .map(|resolved| resolved.display().to_string())
                            .ok_or_else(|| format!("{FILES_ALLOWED} lists a directory that is not absolute or not a directory on this host; list each directory from the root, joined as PATH joins its own"))
                    })
                    .collect::<Result<_, _>>()?,
            ),
            None => own.as_ref().map_or(Reach::Named, |own| {
                Reach::Beside(own.display().to_string())
            }),
        };
        Ok(Self {
            directory,
            own,
            reach,
            vars,
        })
    }

    /// The config's directory, `.` where its path names none.
    fn directory(&self) -> &Path {
        dotted(self.directory)
    }
}

/// `directory`, `.` where it names none.
fn dotted(directory: &Path) -> &Path {
    if directory.as_os_str().is_empty() {
        Path::new(".")
    } else {
        directory
    }
}

/// What this host lets the config at `path` name in `[files] allowed`, and
/// where it took that from, where `vars` name it rightly.
pub(crate) fn reach(path: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    let directory = Path::new(path).parent().unwrap_or(Path::new(""));
    Beside::new(directory, vars)
        .ok()
        .map(|beside| beside.reach.said())
}

/// The directory at `path`, every link followed, where it is one.
fn canonical(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path)
        .ok()
        .filter(|resolved| resolved.is_dir())
}

/// The text of the file at `resolved`, every link followed, read through
/// the handle it was opened as, where that handle is still the file at
/// `resolved` and `resolved` still holds no link once it is open; none
/// where it is not.
pub(crate) fn opened(resolved: &Path) -> std::io::Result<Option<String>> {
    let handle = Handle::from_file(std::fs::File::open(resolved)?)?;
    unmoved(&handle, resolved)
        .then(|| {
            let mut text = String::new();
            handle.as_file().read_to_string(&mut text).map(|_| text)
        })
        .transpose()
}

/// Whether `handle` is the file at `resolved`, which holds no link.
pub(crate) fn unmoved(handle: &Handle, resolved: &Path) -> bool {
    std::fs::canonicalize(resolved).is_ok_and(|again| again == resolved)
        && Handle::from_path(resolved).is_ok_and(|now| now == *handle)
}

impl herald_config::Files for Beside<'_> {
    fn read(&self, file: &str, within: Within<'_>) -> Result<String, Unread> {
        let failed = |error: std::io::Error| Unread::Failed(error.to_string());
        let resolved = std::fs::canonicalize(self.directory().join(file)).map_err(failed)?;
        let inside = match within {
            Within::Beside => self
                .own
                .as_ref()
                .is_some_and(|own| resolved.starts_with(own)),
            Within::Allowed(directory) => {
                resolved.starts_with(directory) && self.reach.holds(&resolved.display().to_string())
            }
        };
        if !inside {
            return Err(Unread::Outside);
        }
        if !resolved.is_file() {
            return Err(Unread::Failed("it is no file".to_owned()));
        }
        opened(&resolved).map_err(failed)?.ok_or(Unread::Outside)
    }

    fn read_inside(&self, file: &str) -> Result<String, String> {
        self.read(file, Within::Beside)
            .map_err(|unread| match unread {
                Unread::Outside => format!(
                    "its links lead outside {}, the config's directory",
                    self.directory().display()
                ),
                Unread::Failed(why) => why,
            })
    }

    fn reach(&self) -> Reach {
        self.reach.clone()
    }

    fn resolved(&self, directory: &str) -> Option<String> {
        canonical(Path::new(directory)).map(|resolved| resolved.display().to_string())
    }

    fn variable(&self, name: &str) -> Option<String> {
        var(self.vars, name).map(str::to_owned)
    }
}
