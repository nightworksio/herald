//! The gallery's site (ADR-0095 decision 6): each of its Markdown pages as
//! an HTML page under herald's own stylesheet, holding no script, no
//! analytics and no third-party asset, and each drawing as it is.

use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, html};

use super::{INDEX, Page};

/// The site's stylesheet, as its pages name it.
const STYLESHEET: &str = "style.css";

/// What the site's stylesheet holds.
const STYLE: &str = "body { max-width: 60rem; margin: 2rem auto; padding: 0 1rem; font-family: system-ui, sans-serif; color: #1f2328; background: #ffffff; line-height: 1.5; }
pre { overflow-x: auto; padding: 1rem; background: #f6f8fa; border-radius: 6px; }
img { max-width: 100%; height: auto; }
a { color: #0969da; }
";

/// The site built from the gallery's `pages`: each Markdown page as HTML,
/// its links to pages as links to theirs, the index as `index.html`; each
/// other file as it is; and the stylesheet.
#[must_use]
pub fn site(pages: &[Page]) -> Vec<Page> {
    let mut built: Vec<Page> = pages
        .iter()
        .map(|page| match page.path.strip_suffix(".md") {
            Some(stem) => Page {
                path: format!("{}.html", if page.path == INDEX { "index" } else { stem }),
                text: html_page(stem, &page.text),
            },
            None => page.clone(),
        })
        .collect();
    built.push(Page {
        path: STYLESHEET.to_owned(),
        text: STYLE.to_owned(),
    });
    built
}

/// The page `markdown` holds as HTML, titled by `stem`.
fn html_page(stem: &str, markdown: &str) -> String {
    let events = Parser::new_ext(markdown, Options::empty()).map(|event| match event {
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: relinked(dest_url),
            title,
            id,
        }),
        other => other,
    });
    let mut body = String::new();
    html::push_html(&mut body, events);
    let title = if stem == "README" {
        "herald gallery".to_owned()
    } else {
        format!("herald gallery: {stem}")
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<link rel=\"stylesheet\" href=\"{STYLESHEET}\">\n</head>\n<body>\n{body}</body>\n</html>\n"
    )
}

/// `url` naming a page's HTML where it names its Markdown.
fn relinked(url: CowStr<'_>) -> CowStr<'_> {
    match url.strip_suffix(".md") {
        Some(stem) if !url.contains("://") => CowStr::from(format!("{stem}.html")),
        _ => url,
    }
}
