use std::fmt;

use crate::env::Env;

/// One live check: its name, the variables it is skipped without, and what
/// it runs.
#[derive(Clone, Copy)]
pub struct Check {
    /// `<service>::<what it proves>`, the name a filter matches.
    pub name: &'static str,
    /// The variables it needs, each a secret or a setting of the `live`
    /// environment; it is skipped where any is unset or empty.
    pub needs: &'static [&'static str],
    /// The check.
    pub run: fn(&Env) -> Result<(), Failure>,
}

/// Why a check failed, worded for the person reading the run, and never
/// holding a secret's value.
#[derive(Debug, PartialEq, Eq)]
pub struct Failure(String);

impl Failure {
    pub(crate) fn new(why: impl Into<String>) -> Self {
        Self(why.into())
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// `Ok` where `holds`, else a failure saying `why`.
pub(crate) fn ensure(holds: bool, why: impl FnOnce() -> String) -> Result<(), Failure> {
    if holds {
        Ok(())
    } else {
        Err(Failure::new(why()))
    }
}

/// The outcome of `checked`, with `cleanup` run after it whatever it was; a
/// cleanup that fails fails the check only where the check itself passed.
pub(crate) fn cleaned<T>(
    checked: Result<T, Failure>,
    cleanup: impl FnOnce() -> Result<(), Failure>,
) -> Result<T, Failure> {
    let cleaned = cleanup();
    match (checked, cleaned) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(failed)) => Err(Failure::new(format!(
            "the check passed, and cleaning up after it failed: {failed}"
        ))),
        (Err(failed), Ok(())) => Err(failed),
        (Err(failed), Err(also)) => Err(Failure::new(format!(
            "{failed}\nCleaning up after it failed too: {also}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cleanup_runs_whatever_the_check_did() {
        assert_eq!(cleaned(Ok(1), || Ok(())), Ok(1));
        assert_eq!(
            cleaned::<()>(Err(Failure::new("late")), || Ok(())),
            Err(Failure::new("late"))
        );
        assert_eq!(
            cleaned(Ok(()), || Err(Failure::new("left"))),
            Err(Failure::new(
                "the check passed, and cleaning up after it failed: left"
            ))
        );
        assert_eq!(
            cleaned::<()>(Err(Failure::new("late")), || Err(Failure::new("left"))),
            Err(Failure::new("late\nCleaning up after it failed too: left"))
        );
    }

    #[test]
    fn ensure_fails_with_its_reason() {
        assert_eq!(ensure(true, || "no".to_owned()), Ok(()));
        assert_eq!(ensure(false, || "no".to_owned()), Err(Failure::new("no")));
    }
}
