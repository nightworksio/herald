use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use libtest_mimic::{Arguments, Failed, Trial};

use crate::check::Check;
use crate::env::Env;

/// Where GitHub Actions reads a step's summary from.
const SUMMARY: &str = "GITHUB_STEP_SUMMARY";

/// What became of one check in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Passed,
    Failed,
    Skipped(Vec<&'static str>),
    NotRun,
}

impl Outcome {
    fn said(&self) -> String {
        match self {
            Self::Passed => "passed".to_owned(),
            Self::Failed => "**failed**".to_owned(),
            Self::Skipped(missing) => format!("skipped: {} not set", missing.join(", ")),
            Self::NotRun => "not run: filtered out".to_owned(),
        }
    }
}

/// Runs every check the arguments select, as the built-in test harness
/// would, each skipped where the environment misses a variable it needs.
/// Each skip is named with what it misses, and where GitHub Actions gives
/// the step a summary, every check's outcome is written to it.
#[must_use]
#[expect(
    clippy::print_stderr,
    reason = "a skip's reason is the harness's own output, beside the test lines it prints"
)]
pub fn run() -> ExitCode {
    let arguments = Arguments::from_args();
    let env = Arc::new(Env::from_process());
    let checks = crate::checks();
    let done: Arc<Mutex<BTreeMap<&'static str, bool>>> = Arc::default();
    let trials = checks
        .iter()
        .map(|check| trial(*check, &env, &done))
        .collect();
    let skips: Vec<(&str, Vec<&str>)> = checks
        .iter()
        .map(|check| (check.name, env.missing(check.needs)))
        .filter(|(_, missing)| !missing.is_empty())
        .collect();
    if !arguments.list {
        for (name, missing) in &skips {
            eprintln!("{name}: skipped, {} not set", missing.join(", "));
        }
    }
    let conclusion = libtest_mimic::run(&arguments, trials);
    if !arguments.list
        && let Some(path) = env.optional(SUMMARY)
    {
        let finished = done.lock().map(|done| done.clone()).unwrap_or_default();
        let table = summary(&outcomes(&checks, &env, &finished));
        let written = OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .and_then(|mut file| file.write_all(table.as_bytes()));
        if let Err(error) = written {
            eprintln!("The step summary could not be written: {error}");
        }
    }
    conclusion.exit_code()
}

fn trial(check: Check, env: &Arc<Env>, done: &Arc<Mutex<BTreeMap<&'static str, bool>>>) -> Trial {
    let skipped = !env.missing(check.needs).is_empty();
    let env = Arc::clone(env);
    let done = Arc::clone(done);
    Trial::test(check.name, move || {
        let result = (check.run)(&env);
        if let Ok(mut done) = done.lock() {
            done.insert(check.name, result.is_ok());
        }
        result.map_err(|failure| Failed::from(failure.to_string()))
    })
    .with_ignored_flag(skipped)
}

fn outcomes(
    checks: &[Check],
    env: &Env,
    finished: &BTreeMap<&'static str, bool>,
) -> Vec<(&'static str, Outcome)> {
    checks
        .iter()
        .map(|check| {
            let missing = env.missing(check.needs);
            let outcome = match finished.get(check.name) {
                Some(true) => Outcome::Passed,
                Some(false) => Outcome::Failed,
                None if !missing.is_empty() => Outcome::Skipped(missing),
                None => Outcome::NotRun,
            };
            (check.name, outcome)
        })
        .collect()
}

fn summary(outcomes: &[(&str, Outcome)]) -> String {
    let mut summary =
        String::from("## herald live checks\n\n| Check | Outcome |\n|-------|---------|\n");
    for (name, outcome) in outcomes {
        let _ = writeln!(summary, "| `{name}` | {} |", outcome.said());
    }
    summary.push('\n');
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_check_is_told_as_it_ended() {
        let checks = [
            Check {
                name: "a::ran",
                needs: &["A"],
                run: |_| Ok(()),
            },
            Check {
                name: "a::broke",
                needs: &["A"],
                run: |_| Ok(()),
            },
            Check {
                name: "b::unset",
                needs: &["A", "B"],
                run: |_| Ok(()),
            },
            Check {
                name: "a::filtered",
                needs: &["A"],
                run: |_| Ok(()),
            },
        ];
        let env = Env::of([("A".to_owned(), "1".to_owned())]);
        let finished = BTreeMap::from([("a::ran", true), ("a::broke", false)]);
        let told = outcomes(&checks, &env, &finished);
        assert_eq!(
            told,
            [
                ("a::ran", Outcome::Passed),
                ("a::broke", Outcome::Failed),
                ("b::unset", Outcome::Skipped(vec!["B"])),
                ("a::filtered", Outcome::NotRun),
            ]
        );
        assert_eq!(
            summary(&told),
            "## herald live checks\n\n| Check | Outcome |\n|-------|---------|\n\
             | `a::ran` | passed |\n| `a::broke` | **failed** |\n\
             | `b::unset` | skipped: B not set |\n| `a::filtered` | not run: filtered out |\n\n"
        );
    }
}
