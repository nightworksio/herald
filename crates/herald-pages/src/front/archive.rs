//! The archive of each feed the instance's discovery document lists: its
//! public entries a page at a time, as the feed's own page reads them,
//! told as the page at the root tells them (ADR-0141).

use std::fmt::Write as _;

use super::announced::{Told, entries};
use super::{archived, closed, opened};
use crate::html::HTML;

/// Where the archive is served, under the server's base: each feed's at
/// this, then its name.
pub const RELEASES: &str = "/releases";

/// One page of a feed's archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive<'a> {
    /// The path every endpoint is served under; empty at the root.
    pub base: &'a str,
    /// The instance's domain.
    pub domain: &'a str,
    /// Every feed the discovery document lists, by its name.
    pub feeds: &'a [&'a str],
    /// The feed the page is of.
    pub feed: &'a str,
    /// The feed's URL, as the discovery document lists it.
    pub json: String,
    /// The public entries of the page, newest first.
    pub told: Vec<Told>,
    /// The sequence the next page lists the entries before, where there
    /// are older ones.
    pub older: Option<u64>,
}

impl Archive<'_> {
    /// The page as an HTML document.
    #[must_use]
    pub fn html(&self) -> String {
        let mut out = opened(self.base, Some(self.domain), Some(self.feed));
        out.push_str("<nav aria-label=\"Feeds\"><ul class=\"feeds\">");
        for name in self.feeds {
            let current = if *name == self.feed {
                " aria-current=\"page\""
            } else {
                ""
            };
            let _ = write!(
                out,
                "<li><a href=\"{}\"{current}>{}</a></li>",
                HTML.escape(&archived(self.base, name)),
                HTML.escape(name)
            );
        }
        let _ = writeln!(
            out,
            "</ul></nav>\n<section aria-labelledby=\"announced\"><h2 id=\"announced\">{}</h2>",
            HTML.escape(self.feed)
        );
        if self.told.is_empty() {
            out.push_str("<p class=\"soft\">This page of the feed holds no public entry.</p>\n");
        }
        entries(&mut out, &self.told);
        let mut onward = Vec::new();
        if let Some(older) = self.older {
            onward.push(format!(
                "<a href=\"{}?before={older}\" rel=\"next\">Older entries</a>",
                HTML.escape(&archived(self.base, self.feed))
            ));
        }
        onward.push(format!(
            "<a href=\"{}/\">The front page</a>",
            HTML.escape(self.base)
        ));
        onward.push(format!(
            "<a href=\"{}\">This feed as JSON</a>",
            HTML.escape(&self.json)
        ));
        let _ = writeln!(
            out,
            "<p class=\"soft\">{}</p></section>",
            onward.join(" · ")
        );
        closed(&mut out);
        out
    }
}
