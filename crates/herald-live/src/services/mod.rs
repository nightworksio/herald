//! One module of checks per service.

use crate::check::Check;

mod deno;
pub(crate) mod discord;
mod forgejo;
mod gitlab;
mod gmail;
mod graph;
mod lambda;
mod mailgun;
mod mastodon;
mod matrix;
mod postmark;
mod resend;
mod ses;
mod slack;
mod spin;
mod teams;
mod workers;

/// Every service's checks.
pub(crate) const ALL: &[&[Check]] = &[
    discord::CHECKS,
    slack::CHECKS,
    teams::CHECKS,
    matrix::CHECKS,
    mastodon::CHECKS,
    resend::CHECKS,
    gmail::CHECKS,
    ses::CHECKS,
    mailgun::CHECKS,
    postmark::CHECKS,
    graph::CHECKS,
    workers::CHECKS,
    deno::CHECKS,
    lambda::CHECKS,
    spin::CHECKS,
    gitlab::CHECKS,
    forgejo::CHECKS,
];

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET_ENDINGS: [&str; 5] = ["TOKEN", "KEY", "SECRET", "PASSWORD", "WEBHOOK"];
    /// The settings a check reads where they are set and goes without where
    /// they are not.
    const OPTIONAL: &[&str] = &[gitlab::URL, forgejo::URL];
    /// The names live.yml sets itself, from the release under test, in
    /// the job's environment.
    const SET_BY_THE_RUN: &[&str] = &[crate::herald::BINARY];

    fn workflow() -> String {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.github/workflows/live.yml"
        );
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn live_yml_hands_each_check_what_it_reads_from_where_it_is_kept() {
        let workflow = workflow();
        let names = ALL
            .iter()
            .flat_map(|checks| checks.iter())
            .flat_map(|check| check.needs.iter())
            .chain(OPTIONAL);
        for name in names {
            if SET_BY_THE_RUN.contains(name) {
                assert!(
                    workflow.contains(&format!("echo \"{name}=")),
                    "live.yml does not set {name}"
                );
                continue;
            }
            let kept = if SECRET_ENDINGS.iter().any(|ending| name.ends_with(ending)) {
                "secrets"
            } else {
                "vars"
            };
            let mapped = format!("          {name}: ${{{{ {kept}.{name} }}}}\n");
            assert!(
                workflow.contains(&mapped),
                "live.yml does not hand {name} from {kept}"
            );
        }
    }

    #[test]
    fn live_yml_hands_no_secret_from_its_settings() {
        for line in workflow().lines() {
            if let Some((name, value)) = line.trim().split_once(": ${{ vars.") {
                assert!(
                    !SECRET_ENDINGS.iter().any(|ending| name.ends_with(ending)),
                    "{name} is handed from the settings: {value}"
                );
            }
        }
    }

    #[test]
    fn each_check_has_a_name_of_its_own_under_its_service() {
        let mut seen = std::collections::BTreeSet::new();
        for check in ALL.iter().flat_map(|checks| checks.iter()) {
            let (service, what) = check.name.split_once("::").unwrap();
            assert!(!service.is_empty() && !what.is_empty(), "{}", check.name);
            assert!(seen.insert(check.name), "{} is named twice", check.name);
        }
    }
}
