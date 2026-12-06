//! `herald doctor --permissions`: what this config needs at each platform,
//! read from what each kind declares, and with `--for actions` what a GitHub
//! Actions job's `permissions:` grants its own token for it (ADR-0100).

use std::io::Write;

use herald_config::{Granted, Grantee, Need, Needs, Role};
use herald_kinds::{Grant, JOB_TOKEN_DOCS, PERMISSIONS_DOCS, UNDOCUMENTED};

/// What a permission a config needs is said with where it depends on what
/// no config decides.
const DEPENDS: &str = "needed only where";

/// What is said of a destination, source or store that needs nothing at a
/// platform.
const NOTHING: &str = "  needs no permission, holds no credential and calls no host";

/// What the requests no entry of a job's `permissions:` can grant its own
/// token are said under.
const CANNOT: &str = "No entry grants the job's own token these:";

/// What the requests no entry GitHub's pages name grants are said under.
const UNNAMED: &str = "GitHub's pages name no entry for these:";

/// Writes to `out` each permission each destination, source and the store
/// of the config `needs` lists uses, the tables that need it, what it
/// depends on where no config decides it, each key naming its credentials,
/// and each host each one calls, each line said on its own so no value
/// breaks one.
pub(crate) fn print(needs: &[Needs], out: &mut dyn Write) {
    let mut lines = vec!["What this config needs at each platform (ADR-0100):".to_owned()];
    if needs.is_empty() {
        lines.extend([String::new(), "No destination, source or store.".to_owned()]);
    }
    for needed in needs {
        lines.push(String::new());
        lines.push(match needed.role {
            Role::Destination => format!("The destination {} ({}):", needed.name, needed.kind),
            Role::Source => format!("The source {} ({}):", needed.name, needed.kind),
            Role::Store => format!("The store ({}):", needed.kind),
        });
        if needed.needs.is_empty() && needed.credentials.is_empty() && needed.hosts.is_empty() {
            lines.push(NOTHING.to_owned());
        }
        for need in &needed.needs {
            lines.extend(said(need));
        }
        for credential in &needed.credentials {
            lines.push(format!("  holds the credential `{credential}`"));
        }
        for host in &needed.hosts {
            lines.push(format!("  calls {host}"));
        }
    }
    for line in &lines {
        crate::say(out, line);
    }
}

/// Writes to `out` the `permissions:` a GitHub Actions job grants its own
/// token, `GITHUB_TOKEN`, for a config needing what `granted` holds, each
/// entry with what needs it, then each request the token makes that no
/// entry grants, with why, each line said on its own so no value breaks
/// one.
pub(crate) fn print_job(granted: &Granted, out: &mut dyn Write) {
    let mut lines = vec![
        "The `permissions:` a GitHub Actions job running this config grants its own token, GITHUB_TOKEN (ADR-0100):".to_owned(),
        String::new(),
        "permissions:".to_owned(),
    ];
    for (entry, holders) in &granted.entries {
        let holders: Vec<String> = holders.iter().map(ToString::to_string).collect();
        lines.push(format!("  {entry} # {}", holders.join(", ")));
    }
    let listed = |cannot: bool| {
        granted
            .ungranted
            .iter()
            .filter_map(|ungranted| match (ungranted.grant, cannot) {
                (Grant::Cannot(why), true) | (Grant::Unnamed(why), false) => Some(format!(
                    "  - {}, {}: {why}",
                    ungranted.holder, ungranted.feature
                )),
                _ => None,
            })
            .collect::<Vec<String>>()
    };
    for (cannot, heading) in [(true, CANNOT), (false, UNNAMED)] {
        let ungranted = listed(cannot);
        if !ungranted.is_empty() {
            lines.push(String::new());
            lines.push(heading.to_owned());
            lines.extend(ungranted);
        }
    }
    lines.push(String::new());
    lines.push(format!(
        "Each entry reaches the repository that contains the workflow alone ({JOB_TOKEN_DOCS}), and each key left out is `none` ({PERMISSIONS_DOCS})."
    ));
    for line in &lines {
        crate::say(out, line);
    }
}

/// A note for each request a source makes with `GITHUB_TOKEN` that no
/// entry of a GitHub Actions job's `permissions:` grants the job's own
/// token, as `granted` holds them, each naming a GitHub App to read as.
pub(crate) fn beyond(granted: &Granted) -> Vec<String> {
    granted
        .ungranted
        .iter()
        .filter(|ungranted| matches!(ungranted.holder, Grantee::Table(Role::Source, _)))
        .filter_map(|ungranted| match ungranted.grant {
            Grant::Cannot(why) => Some(format!(
                "{} reads with GITHUB_TOKEN, and a GitHub Actions job's own token cannot {}: {why}. Give the source a GitHub App to read as, `app` naming a `[github_apps.<name>]` table whose installation reaches it, or a token that does.",
                ungranted.holder, ungranted.feature
            )),
            _ => None,
        })
        .collect()
}

/// The lines saying `need`.
fn said(need: &Need) -> Vec<String> {
    let permit = &need.permit;
    let permission = match permit.platform_permission {
        [] => "no permission beyond the credential".to_owned(),
        [UNDOCUMENTED] => format!("{UNDOCUMENTED}, so it may need a permission herald cannot name"),
        named => named.join(", or "),
    };
    let mut lines = vec![format!("  - {}: {permission}", permit.feature)];
    if !need.by.is_empty() {
        let by: Vec<String> = need.by.iter().map(ToString::to_string).collect();
        lines.push(format!("    for {}", by.join(", ")));
    }
    if !need.depends.is_empty() {
        lines.push(format!("    {DEPENDS} {}", need.depends.join(" and ")));
    }
    lines.push(format!("    why: {}", permit.why));
    lines
}

#[cfg(test)]
mod tests;
