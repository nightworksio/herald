//! `herald doctor --permissions`: what this config needs at each platform,
//! read from what each kind declares (ADR-0100).

use std::fmt::Write as _;
use std::io::Write;

use herald_config::{Need, Needs, Role};
use herald_kinds::UNDOCUMENTED;

/// What a permission a config needs is said with where it depends on what
/// no config decides.
const DEPENDS: &str = "needed only where";

/// Writes to `out` each permission each destination and source of the
/// config `needs` lists uses, the tables that need it, what it depends on
/// where no config decides it, each key naming its credentials, and each
/// host each one calls.
pub(crate) fn print(needs: &[Needs], out: &mut dyn Write) {
    let mut text = String::from("What this config needs at each platform (ADR-0100):\n");
    if needs.is_empty() {
        text.push_str("\nNo destination or source.\n");
    }
    for needed in needs {
        let role = match needed.role {
            Role::Destination => "destination",
            Role::Source => "source",
        };
        let _ = writeln!(text, "\nThe {role} {} ({}):", needed.name, needed.kind);
        for need in &needed.needs {
            text.push_str(&said(need));
        }
        for credential in &needed.credentials {
            let _ = writeln!(text, "  holds the credential `{credential}`");
        }
        for host in &needed.hosts {
            let _ = writeln!(text, "  calls {host}");
        }
    }
    crate::say(out, text.trim_end());
}

/// The lines saying `need`.
fn said(need: &Need) -> String {
    let permit = &need.permit;
    let permission = match permit.platform_permission {
        [] => "no permission beyond the credential".to_owned(),
        [UNDOCUMENTED] => format!("{UNDOCUMENTED}, so it may need a permission herald cannot name"),
        named => named.join(", or "),
    };
    let mut lines = format!("  - {}: {permission}\n", permit.feature);
    if !need.by.is_empty() {
        let by: Vec<String> = need.by.iter().map(ToString::to_string).collect();
        let _ = writeln!(lines, "    for {}", by.join(", "));
    }
    if !need.depends.is_empty() {
        let _ = writeln!(lines, "    {DEPENDS} {}", need.depends.join(" and "));
    }
    let _ = writeln!(lines, "    why: {}", permit.why);
    lines
}

#[cfg(test)]
mod tests;
