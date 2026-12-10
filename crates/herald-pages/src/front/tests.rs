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
            "https://herald.example/herald/herald/v1/feeds/releases",
        )],
        actors: vec![linked(
            "@gate@herald.example",
            "https://herald.example/herald/users/gate",
        )],
        status: true,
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
    assert!(page.contains("<h1>herald.example</h1>"), "{page}");
    assert!(page.contains("<html lang=\"en\">"), "{page}");
    assert_eq!(
        attributes(&page, "href"),
        [
            "/herald/herald/mark.png",
            "https://herald.example/herald/.well-known/herald",
            "https://herald.example/herald/herald/v1/feeds/releases",
            "https://herald.example/herald/users/gate",
            "https://github.com/nightworksio/herald",
        ]
    );
    assert_eq!(attributes(&page, "src"), ["/herald/herald/crab.png"]);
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
        ["/herald/mark.png", "https://github.com/nightworksio/herald"]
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
    assert!(page.contains("<h1>a&lt;b&gt;.example</h1>"), "{page}");
    assert!(
        page.contains("<a href=\"https://a.example/?a=1&amp;b=2\">x&quot;y</a>"),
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
