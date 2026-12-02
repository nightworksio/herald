//! `herald doctor --permissions`: what this config needs at each platform,
//! read from what each kind declares (ADR-0100).

use std::io::Write;

use herald_config::{Need, Needs, Role};
use herald_kinds::UNDOCUMENTED;

/// What a permission a config needs is said with where it depends on what
/// no config decides.
const DEPENDS: &str = "needed only where";

/// Writes to `out` each permission each destination and source of the
/// config `needs` lists uses, the tables that need it, what it depends on
/// where no config decides it, and each host each one calls.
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
        text.push_str(&format!("\nThe {role} {} ({}):\n", needed.name, needed.kind));
        for need in &needed.needs {
            text.push_str(&said(need));
        }
        for host in &needed.hosts {
            text.push_str(&format!("  calls {host}\n"));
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
        lines.push_str(&format!("    for {}\n", by.join(", ")));
    }
    if !need.depends.is_empty() {
        lines.push_str(&format!("    {DEPENDS} {}\n", need.depends.join(" and ")));
    }
    lines.push_str(&format!("    why: {}\n", permit.why));
    lines
}

#[cfg(test)]
mod tests;
