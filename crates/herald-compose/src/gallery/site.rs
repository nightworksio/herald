//! The gallery's site (ADR-0095 decision 6): each of its Markdown pages as
//! an HTML page under herald's own stylesheet, holding no script, no
//! analytics and no third-party asset, and each drawing as it is.

use std::borrow::Cow;

use lunarlight_markdown::html::{Options, Raw, Schemes, render};

use super::{INDEX, Page};

/// The site's stylesheet, as its pages name it.
const STYLESHEET: &str = "style.css";

/// What the site's stylesheet holds.
const STYLE: &str = "body { max-width: 60rem; margin: 2rem auto; padding: 0 1rem; font-family: system-ui, sans-serif; color: #1f2328; background: #ffffff; line-height: 1.5; }
pre { overflow-x: auto; padding: 1rem; background: #f6f8fa; border-radius: 6px; }
img { max-width: 100%; height: auto; }
a { color: #0969da; }
";

/// What the index page ends in: a link to the page of the decision
/// records' index the site holds beside the gallery (ADR-0008 decision 8),
/// `decisions.html`, which `.github/scripts/decisions.py` writes.
const DECISIONS: &str = "<p><a href=\"decisions.html\">herald's decisions</a>: every architecture decision record, by number, title and status.</p>\n";

/// The site built from the gallery's `pages`: each Markdown page as HTML,
/// its links to pages as links to theirs, the index as `index.html`,
/// ending in a link to the decisions' index; each other file as it is;
/// and the stylesheet.
///
/// # Errors
///
/// Where a page's Markdown cannot be read, naming the page and why.
pub fn site(pages: &[Page]) -> Result<Vec<Page>, String> {
    let mut built: Vec<Page> = pages
        .iter()
        .map(|page| {
            let Some(stem) = page.path.strip_suffix(".md") else {
                return Ok(page.clone());
            };
            let (path, after) = if page.path == INDEX {
                ("index.html".to_owned(), DECISIONS)
            } else {
                (format!("{stem}.html"), "")
            };
            let text = html_page(stem, &page.text, after)
                .map_err(|error| format!("{}: {error}", page.path))?;
            Ok(Page { path, text })
        })
        .collect::<Result<_, String>>()?;
    built.push(Page {
        path: STYLESHEET.to_owned(),
        text: STYLE.to_owned(),
    });
    Ok(built)
}

/// The page `markdown` holds as HTML, titled by `stem`, its body ending
/// in `after`. The gallery's Markdown is herald's own, so its HTML is
/// written as it is and its links kept whatever their scheme.
fn html_page(
    stem: &str,
    markdown: &str,
    after: &str,
) -> Result<String, lunarlight_markdown::Error> {
    let options = Options::new()
        .raw(Raw::Kept)
        .schemes(Schemes::Any)
        .links(relinked);
    let mut body = render(markdown, options)?;
    body.push_str(after);
    let title = if stem == "README" {
        "herald gallery".to_owned()
    } else {
        format!("herald gallery: {stem}")
    };
    Ok(format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<link rel=\"stylesheet\" href=\"{STYLESHEET}\">\n</head>\n<body>\n{body}</body>\n</html>\n"
    ))
}

/// `url` naming a page's HTML where it names its Markdown.
fn relinked(url: &str) -> Cow<'_, str> {
    match url.strip_suffix(".md") {
        Some(stem) if !url.contains("://") => Cow::Owned(format!("{stem}.html")),
        _ => Cow::Borrowed(url),
    }
}
