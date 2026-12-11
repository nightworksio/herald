use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest as _, Sha256};

use super::*;

fn linked(text: &str, href: &str) -> Listed {
    Listed {
        text: text.to_owned(),
        href: href.to_owned(),
    }
}

fn shown() -> Front<'static> {
    Front {
        base: "/herald",
        domain: Some("herald.example"),
        discovery: Some("https://herald.example/herald/.well-known/herald".to_owned()),
        feeds: vec![linked(
            "releases",
            "https://herald.example/herald/v1/feeds/releases",
        )],
        actors: vec![linked(
            "@gate@herald.example",
            "https://herald.example/herald/users/gate",
        )],
        told: Vec::new(),
        status: true,
    }
}

fn told(title: &str, link: Option<&str>, notes: &str) -> Told {
    Told {
        feed: "releases".to_owned(),
        project: "nightworksio/herald".to_owned(),
        title: title.to_owned(),
        occurred: "2026-12-10T12:00:00Z".parse().unwrap(),
        link: link.map(str::to_owned),
        notes: notes.to_owned(),
    }
}

fn attributes<'a>(page: &'a str, name: &str) -> Vec<&'a str> {
    page.split(&format!(" {name}=\""))
        .skip(1)
        .filter_map(|rest| rest.split_once('"').map(|(value, _)| value))
        .collect()
}

fn policy() -> &'static str {
    FRONT_HEADERS
        .iter()
        .find(|(name, _)| *name == "content-security-policy")
        .map(|(_, value)| *value)
        .unwrap()
}

#[test]
fn the_page_s_policy_allows_its_own_inline_style_alone() {
    let hashed = STANDARD.encode(Sha256::digest(STYLE.as_bytes()));
    assert!(
        policy().contains(&format!("style-src 'sha256-{hashed}';")),
        "{}",
        policy()
    );
    assert!(policy().starts_with("default-src 'none';"));
    assert!(policy().contains("; font-src data:;"), "{}", policy());
    assert!(STYLE.contains("url(\"data:font/woff2;base64,"));
    assert!(!STYLE.contains("url(\"http"), "{STYLE}");
    let page = shown().html();
    assert!(page.contains(&format!("<style>{STYLE}</style>")), "{page}");
    assert_eq!(page.matches("<style>").count(), 1);
    assert!(!page.contains("<script"), "{page}");
    assert!(!page.contains(" style="), "{page}");
}

#[test]
fn the_page_names_the_domain_and_links_what_it_is_given_and_nothing_else() {
    let page = shown().html();
    assert!(
        page.contains("<title>herald.example | herald</title>"),
        "{page}"
    );
    assert!(page.contains("<h1>herald.<wbr>example</h1>"), "{page}");
    assert!(page.contains("<html lang=\"en\">"), "{page}");
    assert_eq!(
        attributes(&page, "href"),
        [
            "/herald/mark.png",
            "https://herald.example/herald/.well-known/herald",
            "/herald/releases/releases",
            "https://herald.example/herald/v1/feeds/releases",
            "https://herald.example/herald/users/gate",
            "https://github.com/nightworksio/herald",
        ]
    );
    assert_eq!(attributes(&page, "src"), ["/herald/crab.png"]);
    assert_eq!(attributes(&page, "alt"), [""]);
    assert!(page.contains(">releases</a>"), "{page}");
    assert!(page.contains(">@gate@herald.example</a>"), "{page}");
    assert!(page.contains("status page is served here"), "{page}");
    assert!(!page.contains("Nothing herald publishes"), "{page}");
}

#[test]
fn a_page_on_a_host_that_serves_nothing_published_names_herald_alone() {
    let page = Front::default().html();
    assert!(page.contains("<title>herald</title>"), "{page}");
    assert!(page.contains("<h1>herald</h1>"), "{page}");
    assert_eq!(
        attributes(&page, "href"),
        ["/mark.png", "https://github.com/nightworksio/herald"]
    );
    assert!(
        page.contains("Nothing herald publishes is served at this address."),
        "{page}"
    );
    assert!(!page.contains("status page"), "{page}");
    assert!(!page.contains("<section"), "{page}");
}

#[test]
fn every_value_the_page_shows_is_escaped() {
    let page = Front {
        domain: Some("a<b>.example"),
        feeds: vec![linked("x\"y", "https://a.example/?a=1&b=2")],
        ..Front::default()
    }
    .html();
    assert!(page.contains("<h1>a&lt;b&gt;.<wbr>example</h1>"), "{page}");
    assert!(
        page.contains("<li><a href=\"/releases/x%22y\">x&quot;y</a> · <a href=\"https://a.example/?a=1&amp;b=2\">JSON</a></li>"),
        "{page}"
    );
    assert!(!page.contains("a<b>"), "{page}");
}

#[test]
fn the_crab_is_a_png_of_one_pixel_a_cell_with_transparency() {
    assert_eq!(&CRAB_PNG[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&CRAB_PNG[16..24], [0, 0, 0, 49, 0, 0, 0, 43]);
    assert!(
        CRAB_PNG.windows(4).any(|chunk| chunk == b"tRNS"),
        "no transparency"
    );
    assert!(CRAB_PNG.len() < 1024, "{}", CRAB_PNG.len());
}

#[test]
fn the_mark_is_a_png_256_pixels_square() {
    assert_eq!(&MARK_PNG[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&MARK_PNG[12..16], b"IHDR");
    assert_eq!(&MARK_PNG[16..24], [0, 0, 1, 0, 0, 0, 1, 0]);
    assert!(MARK_PNG.len() < 1024, "{}", MARK_PNG.len());
}

#[test]
fn each_entry_tells_its_title_project_day_and_feed_and_its_notes_newest_open() {
    let page = Front {
        told: vec![
            told(
                "herald 1.2.0",
                Some("https://github.com/nightworksio/herald/releases/tag/v1.2.0"),
                "## Added\n\n- the **page**",
            ),
            told("herald 1.1.0", None, ""),
            told("herald <1.0.0>", None, "Fixed."),
        ],
        ..shown()
    }
    .html();
    assert!(
        page.contains("<h2 id=\"announced\">Announced</h2>"),
        "{page}"
    );
    assert!(
        page.contains("<h3><a href=\"https://github.com/nightworksio/herald/releases/tag/v1.2.0\">herald 1.2.0</a></h3>"),
        "{page}"
    );
    assert!(
        page.contains("<p class=\"byline\">nightworksio/herald · <time datetime=\"2026-12-10T12:00:00Z\">10 December 2026</time> · in releases</p>"),
        "{page}"
    );
    assert!(
        page.contains("<details open><summary>Notes</summary><div class=\"notes\"><h2>Added</h2>"),
        "{page}"
    );
    assert!(page.contains("<strong>page</strong>"), "{page}");
    assert!(
        page.contains("<h3>herald 1.1.0</h3><p class=\"byline\">"),
        "{page}"
    );
    assert_eq!(page.matches("<details").count(), 2, "{page}");
    assert_eq!(page.matches("<details open>").count(), 1, "{page}");
    assert!(page.contains("<h3>herald &lt;1.0.0&gt;</h3>"), "{page}");
    assert!(
        page.find("Announced") < page.find("Found by other heralds"),
        "{page}"
    );
}

#[test]
fn an_entry_s_notes_show_raw_html_as_text_and_load_nothing() {
    let page = Front {
        told: vec![told(
            "x",
            None,
            "<script>alert(1)</script> <img src=\"https://t.example/p.png\">\n\n![shot](https://img.example/a.png) [run](javascript:alert(1)) [ok](https://ok.example/)",
        )],
        ..Front::default()
    }
    .html();
    assert!(!page.contains("<script"), "{page}");
    assert!(!page.contains("<img src=\"https://"), "{page}");
    assert!(page.contains("&lt;script&gt;"), "{page}");
    assert!(
        page.contains("href=\"https://img.example/a.png\""),
        "{page}"
    );
    assert!(!page.contains("javascript:"), "{page}");
    assert!(page.contains("href=\"https://ok.example/\""), "{page}");
    assert_eq!(page.matches("<img").count(), 1, "{page}");
    assert!(page.contains("&lt;img src="), "{page}");
}

#[test]
fn a_page_with_no_entries_tells_no_announcements() {
    let page = shown().html();
    assert!(!page.contains("Announced"), "{page}");
    assert!(!page.contains("<article"), "{page}");
}

#[test]
fn the_page_links_every_announcement_a_page_at_a_time() {
    let page = Front {
        told: vec![told("herald 1.2.0", None, "")],
        ..shown()
    }
    .html();
    assert!(
        page.contains("<a href=\"/herald/releases\">Every announcement</a>"),
        "{page}"
    );
}

fn archive(older: Option<u64>, told: Vec<Told>) -> String {
    Archive {
        base: "/herald",
        domain: "herald.example",
        feeds: &["releases", "night works"],
        feed: "night works",
        json: "https://herald.example/herald/v1/feeds/night%20works".to_owned(),
        told,
        older,
    }
    .html()
}

#[test]
fn an_archive_page_names_its_feed_among_the_others_and_leads_to_the_older_entries() {
    let page = archive(Some(41), vec![told("herald 1.2.0", None, "Fixed.")]);
    assert!(
        page.contains("<title>night works | herald.example | herald</title>"),
        "{page}"
    );
    assert!(
        page.contains("<li><a href=\"/herald/releases/releases\">releases</a></li>"),
        "{page}"
    );
    assert!(
        page.contains("<li><a href=\"/herald/releases/night%20works\" aria-current=\"page\">night works</a></li>"),
        "{page}"
    );
    assert!(
        page.contains("<h2 id=\"announced\">night works</h2>"),
        "{page}"
    );
    assert!(page.contains("<h3>herald 1.2.0</h3>"), "{page}");
    assert!(
        page.contains(
            "<a href=\"/herald/releases/night%20works?before=41\" rel=\"next\">Older entries</a>"
        ),
        "{page}"
    );
    assert!(
        page.contains("<a href=\"/herald/\">The front page</a>"),
        "{page}"
    );
    assert!(
        page.contains(
            "<a href=\"https://herald.example/herald/v1/feeds/night%20works\">This feed as JSON</a>"
        ),
        "{page}"
    );
    assert!(!page.contains("<script"), "{page}");
}

#[test]
fn the_last_page_of_an_archive_says_so_and_leads_nowhere_older() {
    let page = archive(None, Vec::new());
    assert!(
        page.contains("This page of the feed holds no public entry."),
        "{page}"
    );
    assert!(!page.contains("Older entries"), "{page}");
    assert!(!page.contains("<article"), "{page}");
}

#[test]
fn a_page_with_actors_alone_says_nothing_of_serving_nothing() {
    let page = Front {
        domain: Some("herald.example"),
        actors: vec![linked(
            "@gate@herald.example",
            "https://herald.example/users/gate",
        )],
        ..Front::default()
    }
    .html();
    assert!(page.contains(">@gate@herald.example</a>"), "{page}");
    assert!(!page.contains("Nothing herald publishes"), "{page}");
}

#[test]
fn a_page_with_feeds_alone_says_nothing_of_serving_nothing() {
    let page = Front {
        domain: Some("herald.example"),
        feeds: vec![linked(
            "releases",
            "https://herald.example/v1/feeds/releases",
        )],
        ..Front::default()
    }
    .html();
    assert!(page.contains(">releases</a>"), "{page}");
    assert!(!page.contains("Nothing herald publishes"), "{page}");
}
