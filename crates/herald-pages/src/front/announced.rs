//! What the page tells of each entry the instance's feeds list: its title
//! linked where it names a link, its project, its day and its feed, and its
//! notes, Markdown rendered as HTML that shows its raw HTML as text, keeps
//! only web and mail links, shows each link's address, and links an image
//! rather than showing it (ADR-0141).

use std::fmt::Write as _;

use herald_core::{Bullet, Emphases, Escape, Fences, Heading, Links, Markup, convert};
use jiff::Timestamp;

use super::RELEASES;
use crate::html::HTML;

/// How an entry's notes are written: HTML beside a plain body the page
/// does not show.
const NOTES: Markup = Markup {
    escape: Escape::Neutral,
    links: Links::Spelled,
    heading: Heading::Bare,
    marks: Emphases {
        emphasis: "",
        strong: "",
        strike: "",
    },
    fences: Fences::None,
    bullet: Bullet::Symbol('-'),
    html: true,
    pills: None,
};

/// How an entry's day is written.
const DAY: &str = "%-d %B %Y";

/// One entry a feed of the instance lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// The feed that lists it.
    pub feed: String,
    /// Its project.
    pub project: String,
    /// Its title.
    pub title: String,
    /// When it happened.
    pub occurred: Timestamp,
    /// Where it leads: its release, else its first link.
    pub link: Option<String>,
    /// Its notes, as Markdown.
    pub notes: String,
}

/// The section telling `told`, newest first, the first one's notes open,
/// and where every older one is, under `base`; nothing where there is none.
pub(super) fn announced(out: &mut String, told: &[Told], base: &str) {
    if told.is_empty() {
        return;
    }
    out.push_str("<section aria-labelledby=\"announced\"><h2 id=\"announced\">Announced</h2>\n");
    entries(out, told);
    let _ = writeln!(
        out,
        "<p class=\"soft\"><a href=\"{}\">Every announcement</a>, a page at a time.</p></section>",
        HTML.escape(&format!("{base}{RELEASES}"))
    );
}

/// Each of `told`, newest first, the first one's notes open.
pub(super) fn entries(out: &mut String, told: &[Told]) {
    for (at, entry) in told.iter().enumerate() {
        let title = HTML.escape(&entry.title).into_owned();
        let heading = entry.link.as_ref().map_or_else(
            || title.clone(),
            |link| format!("<a href=\"{}\">{title}</a>", HTML.escape(link)),
        );
        let _ = write!(
            out,
            "<article><h3>{heading}</h3><p class=\"byline\">{} · <time datetime=\"{}\">{}</time> · in {}</p>",
            HTML.escape(&entry.project),
            entry.occurred,
            entry.occurred.strftime(DAY),
            HTML.escape(&entry.feed),
        );
        if let Some(notes) = convert(&entry.notes, NOTES)
            .html()
            .filter(|notes| !notes.is_empty())
        {
            let open = if at == 0 { " open" } else { "" };
            let _ = write!(
                out,
                "<details{open}><summary>Notes</summary><div class=\"notes\">{notes}</div></details>"
            );
        }
        out.push_str("</article>\n");
    }
}
