use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

use crate::check::Failure;
use crate::env::{Env, Secret, scrubbed};

/// The variable naming the herald binary under test.
pub(crate) const BINARY: &str = "HERALD_LIVE_BIN";

/// The variables of the checks' own environment each program they run is
/// also given, so it finds its tools and a home; every other variable it
/// reads is given by the check.
const PASSED_ON: [&str; 3] = ["PATH", "HOME", "TMPDIR"];

/// A program the checks run, given only the variables a check names beside
/// [`PASSED_ON`].
pub(crate) struct Program {
    path: PathBuf,
    passed_on: Vec<(&'static str, String)>,
}

/// The herald binary under test.
pub(crate) struct Herald(Program);

/// A variable a herald run is given.
#[derive(Clone, Copy)]
pub(crate) enum Given<'a> {
    /// A setting, by its name and value.
    Var(&'a str, &'a str),
    /// A secret, under the name herald.toml names it by.
    Secret(&'a str, &'a Secret),
}

impl<'a> Given<'a> {
    /// `secret` under its own name.
    pub(crate) fn secret(secret: &'a Secret) -> Self {
        Self::Secret(secret.name(), secret)
    }
}

/// What a program run printed, each secret it was given scrubbed.
pub(crate) struct Ran {
    pub(crate) out: String,
    pub(crate) err: String,
    code: Option<i32>,
}

impl Ran {
    /// Whether it exited 0.
    pub(crate) fn passed(&self) -> bool {
        self.code == Some(0)
    }

    /// The run, where it exited 0; else a failure naming `what` and showing
    /// what it printed.
    pub(crate) fn succeeded(self, what: &str) -> Result<Self, Failure> {
        if self.passed() {
            return Ok(self);
        }
        Err(Failure::new(format!(
            "{what} exited {}\n--- stdout\n{}\n--- stderr\n{}",
            self.code
                .map_or_else(|| "on a signal".to_owned(), |code| code.to_string()),
            self.out,
            self.err
        )))
    }
}

impl Program {
    /// The program `name`, found on `env`'s `PATH`.
    pub(crate) fn named(env: &Env, name: &str) -> Self {
        Self::at(env, PathBuf::from(name))
    }

    fn at(env: &Env, path: PathBuf) -> Self {
        Self {
            path,
            passed_on: PASSED_ON
                .iter()
                .filter_map(|name| Some((*name, env.optional(name)?.to_owned())))
                .collect(),
        }
    }

    /// The program run in `directory` with `args`, given `given`.
    pub(crate) fn run_in(
        &self,
        directory: &Path,
        args: &[&OsStr],
        given: &[Given<'_>],
    ) -> Result<Ran, Failure> {
        let mut command = Command::new(&self.path);
        command.env_clear().current_dir(directory).args(args);
        for (name, value) in &self.passed_on {
            command.env(name, value);
        }
        let mut secrets = Vec::new();
        for given in given {
            match given {
                Given::Var(name, value) => command.env(name, value),
                Given::Secret(name, secret) => {
                    secrets.push(*secret);
                    command.env(name, secret.expose())
                }
            };
        }
        let output = command.output().map_err(|error| {
            Failure::new(format!("{} could not be run: {error}", self.path.display()))
        })?;
        Ok(Ran {
            out: scrubbed(&String::from_utf8_lossy(&output.stdout), &secrets),
            err: scrubbed(&String::from_utf8_lossy(&output.stderr), &secrets),
            code: output.status.code(),
        })
    }
}

impl Herald {
    /// The binary [`BINARY`] names.
    pub(crate) fn of(env: &Env) -> Result<Self, Failure> {
        let binary = env.var(BINARY).map_err(|_| {
            Failure::new(format!(
                "{BINARY} names no herald binary; set it to the binary under test"
            ))
        })?;
        Ok(Self(Program::at(env, PathBuf::from(binary))))
    }

    /// herald run in `place` with its config and `args`, given `given`.
    pub(crate) fn run(
        &self,
        place: &Place,
        args: &[&str],
        given: &[Given<'_>],
    ) -> Result<Ran, Failure> {
        let config = place.config();
        let mut all: Vec<&OsStr> = vec![OsStr::new("--config"), config.as_os_str()];
        all.extend(args.iter().map(OsStr::new));
        self.0.run_in(place.path(), &all, given)
    }
}

/// A directory of its own for one check's herald runs: its config, its
/// store and the files it hands herald, removed when the check ends.
pub(crate) struct Place {
    directory: TempDir,
}

/// The file the config is written to.
const CONFIG: &str = "herald.toml";

impl Place {
    /// A new directory holding `config` as herald.toml.
    pub(crate) fn new(config: &str) -> Result<Self, Failure> {
        let directory = tempfile::tempdir()
            .map_err(|error| Failure::new(format!("no directory could be made: {error}")))?;
        let place = Self { directory };
        place.write(CONFIG, config)?;
        Ok(place)
    }

    pub(crate) fn path(&self) -> &Path {
        self.directory.path()
    }

    pub(crate) fn config(&self) -> PathBuf {
        self.path().join(CONFIG)
    }

    /// `contents` written to `name` in it, and its path.
    pub(crate) fn write(&self, name: &str, contents: &str) -> Result<PathBuf, Failure> {
        let path = self.path().join(name);
        std::fs::write(&path, contents).map_err(|error| {
            Failure::new(format!("{} could not be written: {error}", path.display()))
        })?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_run_shows_its_output() {
        let ran = Ran {
            out: "out".to_owned(),
            err: "err".to_owned(),
            code: Some(2),
        };
        assert_eq!(
            ran.succeeded("doctor").err(),
            Some(Failure::new(
                "doctor exited 2\n--- stdout\nout\n--- stderr\nerr"
            ))
        );
    }

    #[test]
    fn a_place_holds_its_config() {
        let place = Place::new("version = 1\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(place.config()).unwrap(),
            "version = 1\n"
        );
    }

    #[test]
    fn without_a_binary_no_herald_runs() {
        let env = Env::of([]);
        assert_eq!(
            Herald::of(&env).err(),
            Some(Failure::new(
                "HERALD_LIVE_BIN names no herald binary; set it to the binary under test"
            ))
        );
    }
}
