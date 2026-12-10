//! The page herald answers at the root of its base: herald named, with
//! links to what the host already serves to anyone, as one document with
//! its style inline, no script and nothing asked of another host, light or
//! dark as the reader's system is (ADR-0141).

use std::fmt::Write as _;

use herald_core::itself;

use crate::html::escaped;

mod announced;

pub use announced::Told;

pub use herald_core::itself::MARK;

/// herald's mark, the crab and its trumpet, as a PNG 256 pixels square.
pub const MARK_PNG: &[u8] = include_bytes!("mark.png");

/// Where the crab the page shows is served, under the server's base.
pub const CRAB: &str = "/crab.png";

/// The crab and its trumpet cut out, as herald.build's masthead draws it:
/// one pixel a cell, the rest transparent.
pub const CRAB_PNG: &[u8] = include_bytes!("crab.png");

/// The headers the mark and the crab are served with: kept for a day, and
/// read as an image alone.
pub const IMAGE_HEADERS: [(&str, &str); 2] = [
    ("cache-control", "public, max-age=86400"),
    ("x-content-type-options", "nosniff"),
];

/// The page's style, inline.
const STYLE: &str = include_str!("front.css");

/// The headers the page is served with: its own inline style, allowed by
/// its SHA-256, the letters that style carries, and images from herald
/// alone.
pub const FRONT_HEADERS: [(&str, &str); 6] = crate::headers(
    "default-src 'none'; style-src 'sha256-hfE3FcyV9pu8hQMUNnSCIhf9Zqhy2uoz2Uu+bLGFD0c='; font-src data:; img-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
);

/// A link the page lists: what it reads as, and where it leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// What it reads as.
    pub text: String,
    /// Where it leads.
    pub href: String,
}

/// What the page shows, all of it served to anyone on the host it is
/// asked on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Front<'a> {
    /// The path every endpoint is served under; empty at the root.
    pub base: &'a str,
    /// The domain it is asked on, where the instance or one of its actors
    /// is served there.
    pub domain: Option<&'a str>,
    /// The URL of the instance's discovery document, where the instance is
    /// served on the domain.
    pub discovery: Option<String>,
    /// Each feed the discovery document lists, by its name.
    pub feeds: Vec<Listed>,
    /// Each actor served on the domain, by its handle.
    pub actors: Vec<Listed>,
    /// The newest entries the feeds list, newest first.
    pub told: Vec<Told>,
    /// Whether the host serves the operator's status page.
    pub status: bool,
}

impl Front<'_> {
    /// The page as an HTML document.
    #[must_use]
    pub fn html(&self) -> String {
        let mark = escaped(&format!("{}{MARK}", self.base));
        let crab = escaped(&format!("{}{CRAB}", self.base));
        let (heading, title) = self.domain.map_or_else(
            || (itself::NAME.to_owned(), itself::NAME.to_owned()),
            |domain| {
                (
                    escaped(domain),
                    format!("{} | {}", escaped(domain), itself::NAME),
                )
            },
        );
        let mut out = format!(
            "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <meta name=\"referrer\" content=\"no-referrer\">\
             <meta name=\"color-scheme\" content=\"dark light\">\
             <title>{title}</title><link rel=\"icon\" type=\"image/png\" href=\"{mark}\">\
             <style>{STYLE}</style></head>\n<body><main><header>\
             <img src=\"{crab}\" alt=\"\" width=\"147\" height=\"129\"><h1>{heading}</h1></header>\n\
             <p class=\"folio\">Served by {}, which announces what happened to the places people gather.</p>\n",
            itself::NAME,
        );
        announced::announced(&mut out, &self.told);
        if let Some(discovery) = &self.discovery {
            let _ = writeln!(
                out,
                "<section aria-labelledby=\"discovery\"><h2 id=\"discovery\">Found by other heralds</h2>\
                 <p><a href=\"{}\">The discovery document</a> names this instance's API, software and keys.</p></section>",
                escaped(discovery)
            );
        }
        listed(
            &mut out,
            (
                "feeds",
                "Feeds",
                "Each lists what it publishes, newest first.",
            ),
            &self.feeds,
        );
        listed(
            &mut out,
            (
                "fediverse",
                "On the fediverse",
                "Follow each from any fediverse account by its handle.",
            ),
            &self.actors,
        );
        if self.discovery.is_none() && self.feeds.is_empty() && self.actors.is_empty() {
            out.push_str(
                "<p class=\"soft\">Nothing herald publishes is served at this address.</p>\n",
            );
        }
        if self.status {
            out.push_str(
                "<p class=\"soft\">Its operator's status page is served here, and opens only to those the operator lets in.</p>\n",
            );
        }
        let _ = writeln!(
            out,
            "</main><footer><div><h2>{name}</h2><p>Free software, MIT or Apache 2.0, you choose: \
             <a href=\"{}\">{name} on GitHub</a>.</p></div></footer></body></html>",
            herald_core::repository!(),
            name = itself::NAME,
        );
        out
    }
}

/// The section `id`, headed `heading` and told by `told`, listing
/// `links`, where there is one.
fn listed(out: &mut String, (id, heading, told): (&str, &str, &str), links: &[Listed]) {
    if links.is_empty() {
        return;
    }
    let _ = write!(
        out,
        "<section aria-labelledby=\"{id}\"><h2 id=\"{id}\">{heading}</h2><p>{told}</p><ul>"
    );
    for link in links {
        let _ = write!(
            out,
            "<li><a href=\"{}\">{}</a></li>",
            escaped(&link.href),
            escaped(&link.text)
        );
    }
    out.push_str("</ul></section>\n");
}

#[cfg(test)]
mod tests;
