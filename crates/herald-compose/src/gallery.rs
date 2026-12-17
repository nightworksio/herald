//! The gallery (ADR-0095 decisions 5 and 6): for each destination kind
//! `herald preview --destination` renders, each kind herald announces and
//! each of its samples, the message as text, as the requests the
//! destination sends, and as a drawing of how it looks.

use std::fmt::Write as _;

use herald_config::Config;
use herald_core::itself::unversioned;
use herald_flows::{Against, Previewed, Sampling, preview_samples};

use crate::preview;

mod drawn;
mod site;

pub use drawn::drawn;
pub use site::site;

/// The directory the gallery's pages are committed to, from the
/// repository's root.
pub const GALLERY: &str = ".docs/gallery";

/// The lines of a block an entry shows before the rest are cut.
const SHOWN_LINES: usize = 40;

/// The characters of a line an entry shows before the rest are cut.
const SHOWN_CHARACTERS: usize = 600;

/// The gallery's index page.
pub const INDEX: &str = "README.md";

/// One file of the gallery: its path under [`GALLERY`] and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Its path under [`GALLERY`].
    pub path: String,
    /// What it holds.
    pub text: String,
}

/// Every page of the gallery: the index, a page per destination kind, and
/// a drawing per entry.
///
/// # Errors
///
/// Why a destination kind's preview config does not load.
pub async fn gallery() -> Result<Vec<Page>, String> {
    let kinds = crate::kinds();
    let destinations = kinds.previewed();
    let mut pages = vec![Page {
        path: INDEX.to_owned(),
        text: index(&destinations),
    }];
    for destination in destinations {
        pages.extend(destination_pages(destination, &previewed_config(destination)?).await);
    }
    Ok(pages)
}

/// The config `herald preview --destination <destination>` renders
/// against, read from no file.
pub(crate) fn previewed_config(destination: &str) -> Result<Config, String> {
    let kinds = crate::kinds();
    let text = herald_config::destined(destination, &kinds)
        .ok_or_else(|| format!("{destination} renders no template"))?;
    loaded(&text, &kinds)
}

/// The config `text` holds, read from no file, or every mistake in it.
fn loaded(text: &str, kinds: &herald_config::Kinds) -> Result<Config, String> {
    herald_config::load(herald_config::CONFIG, text, &unread, kinds)
        .map_err(|errors| errors.to_string())
}

/// Why the file at `path` a gallery config names is not read: it reads
/// none.
fn unread(path: &str) -> Result<String, String> {
    Err(format!("{path} is not read"))
}

/// The index page, naming each of `destinations`' pages.
fn index(destinations: &[&str]) -> String {
    let mut text = String::from(
        "# Gallery\n\nEach kind herald announces, rendered against each of its samples with the template herald ships for it, as each destination shows it: a drawing of how it looks, the text `herald preview` prints, and the requests the destination is sent, as `herald preview --format wire` prints them, herald's version shown as `«version»`. `cargo run -p herald-compose --example gallery` writes these pages.\n\n",
    );
    for destination in destinations {
        let _ = writeln!(text, "- [{destination}]({destination}.md)");
    }
    text
}

/// The page of `destination` and the drawing of each entry on it.
async fn destination_pages(destination: &str, config: &Config) -> Vec<Page> {
    let mut page = format!("# {destination}\n");
    let mut drawings = Vec::new();
    let mut route = String::new();
    for shown in preview_samples(config, Sampling::default()) {
        if shown.route.as_str() != route {
            route = shown.route.as_str().to_owned();
            let _ = write!(page, "\n## {route}\n");
        }
        let name = entry_name(&shown);
        let svg = format!("{destination}/{route}-{name}.svg");
        let wire = preview::wire_lines(config, &shown)
            .await
            .0
            .into_iter()
            .map(unversioned_line)
            .collect();
        let (json, _) = preview::as_json(config, &shown).await;
        let all = command(destination, &shown);
        let _ = write!(
            page,
            "\n### {name}\n\n![{route} ({name}) on {destination}]({svg})\n\n```text\n{}\n```\n\n```text\n{}\n```\n",
            clipped(preview::rendered(&shown), &all),
            clipped(wire, &format!("{all} --format wire")),
        );
        drawings.push(Page {
            path: svg,
            text: drawn(destination, &json),
        });
    }
    let mut pages = vec![Page {
        path: format!("{destination}.md"),
        text: page,
    }];
    pages.extend(drawings);
    pages
}

/// The `herald preview` command that prints all of `shown` on
/// `destination`.
fn command(destination: &str, shown: &Previewed) -> String {
    let base = format!("herald preview --destination {destination}");
    match &shown.against {
        Some(Against::Sample(kind, sample)) => {
            format!("{base} --kind {kind} --sample {}", sample.name())
        }
        Some(Against::Report(name)) => format!("{base} --report {name}"),
        _ => base,
    }
}

/// `lines` as one block of at most [`SHOWN_LINES`] lines of at most
/// [`SHOWN_CHARACTERS`] characters each, a line cut before the word it
/// cuts, saying `command` prints what was cut.
fn clipped(lines: Vec<String>, command: &str) -> String {
    let mut cut = lines.len() > SHOWN_LINES;
    let mut shown: Vec<String> = lines
        .into_iter()
        .take(SHOWN_LINES)
        .map(|line| {
            if line.chars().count() <= SHOWN_CHARACTERS {
                return line;
            }
            cut = true;
            let kept: String = line.chars().take(SHOWN_CHARACTERS).collect();
            format!("{}…", kept.trim_end_matches(char::is_alphanumeric))
        })
        .collect();
    if cut {
        shown.push(format!("… cut here; `{command}` prints it all"));
    }
    shown.join("\n")
}

/// `line` of the wire output, herald's version in a `User-Agent` shown as
/// `«version»`, so the gallery is the same whatever version writes it.
fn unversioned_line(line: String) -> String {
    if line.trim_start().starts_with("User-Agent: ") {
        unversioned(&line)
    } else {
        line
    }
}

/// The name of `shown`'s entry on its route's section.
fn entry_name(shown: &Previewed) -> String {
    match &shown.against {
        Some(Against::Sample(_, sample)) => sample.name().to_owned(),
        Some(Against::Report(name)) => name.clone(),
        Some(Against::Group(members)) => format!("group-of-{members}"),
        None => "event".to_owned(),
    }
}

#[cfg(test)]
mod tests;
