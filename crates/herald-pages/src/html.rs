//! The page as HTML: server-rendered, no script, every value escaped.

use std::fmt::Write as _;

use crate::{Did, Entry, Page};

/// `text` with the characters HTML reads escaped.
#[must_use]
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// One row of the table: when, the run, what, and what came of it.
fn row(out: &mut String, (at, run): (&str, &str), what: &str, outcome: &str) {
    let _ = writeln!(
        out,
        "<tr><td><time>{}</time></td><td>{}</td><td>{}</td><td>{}</td></tr>",
        escaped(at),
        escaped(run),
        escaped(what),
        escaped(outcome)
    );
}

/// The rows of `entry`: one for each route of an event, one for an event no
/// route took, or one for a press.
fn rows(out: &mut String, entry: &Entry) {
    let at = entry.at.to_string();
    let when = (at.as_str(), entry.run);
    match &entry.did {
        Did::Event(event) => {
            let private = if event.private { " (private)" } else { "" };
            let what = format!(
                "{} {} {} of {}{private}",
                event.source, event.kind, event.identity, event.project
            );
            for outcome in event.outcomes() {
                row(out, when, &what, &outcome);
            }
        }
        Did::Press(press) => {
            let on = press.pull.as_ref().map_or_else(String::new, |pull| {
                format!(" of {}/{}#{}", pull.host, pull.repository, pull.number)
            });
            let what = format!("{} pressed on {}{on}", press.verb, press.destination);
            row(out, when, &what, press.answer);
        }
    }
}

/// `page` as an HTML document, its stylesheet at `stylesheet`.
pub(crate) fn page(page: &Page, stylesheet: &str) -> String {
    let mut out = String::from(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"referrer\" content=\"no-referrer\"><title>herald status</title>",
    );
    let _ = writeln!(
        out,
        "<link rel=\"stylesheet\" href=\"{}\"></head>\n<body><main><h1>herald status</h1>\n\
         <p>What herald did, newest first, as of <time>{}</time>.</p>",
        escaped(stylesheet),
        page.at
    );
    if page.entries.is_empty() {
        out.push_str("<p>The activity record holds nothing.</p>\n");
    } else {
        out.push_str(
            "<table><thead><tr><th>When</th><th>Run</th><th>What</th><th>Outcome</th></tr></thead><tbody>\n",
        );
        for entry in &page.entries {
            rows(&mut out, entry);
        }
        out.push_str("</tbody></table>\n");
    }
    if page.unshown > 0 {
        let _ = writeln!(
            out,
            "<p>{} older entries are kept and not shown.</p>",
            page.unshown
        );
    }
    if page.uncounted > 0 {
        let _ = writeln!(
            out,
            "<p>{} more entries were counted on busy days but not kept.</p>",
            page.uncounted
        );
    }
    if !page.refused.is_empty() {
        out.push_str("<h2>Refused requests</h2>\n<ul>\n");
        for refused in &page.refused {
            let _ = writeln!(
                out,
                "<li>{} requests to {} refused: {}, the last at <time>{}</time></li>",
                refused.count,
                escaped(&refused.to),
                escaped(refused.why),
                refused.last
            );
        }
        out.push_str("</ul>\n");
    }
    out.push_str("</main></body></html>\n");
    out
}
