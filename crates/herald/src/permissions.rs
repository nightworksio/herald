//! `herald doctor --permissions`: what this config needs at each platform,
//! read from what each kind declares (ADR-0100).

use std::io::Write;

use herald_config::{Need, Needs, Role};
use herald_kinds::UNDOCUMENTED;

/// What a permission a config needs is said with where it depends on what
/// no config decides.
const DEPENDS: &str = "needed only where";

/// What is said of a destination, source or store that needs nothing at a
/// platform.
const NOTHING: &str = "  needs no permission, holds no credential and calls no host";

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
