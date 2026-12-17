use std::path::Path;

use super::{GALLERY, INDEX, Page, clipped, gallery, site};

#[path = "../../examples/gallery/committed.rs"]
mod committed;

#[test]
fn the_committed_gallery_is_the_one_herald_generates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(GALLERY);
    let committed = committed::read(&root, "").unwrap();
    let mut generated = pollster::block_on(gallery()).unwrap();
    generated.sort_by(|one, other| one.path.cmp(&other.path));
    let paths = |pages: &[Page]| {
        pages
            .iter()
            .map(|page| page.path.clone())
            .collect::<Vec<_>>()
    };
    let regenerate = "regenerate it: cargo run -p herald-compose --example gallery";
    assert_eq!(paths(&committed), paths(&generated), "{regenerate}");
    for (committed, generated) in committed.iter().zip(&generated) {
        assert!(
            committed.text == generated.text,
            "{}: {regenerate}",
            generated.path
        );
    }
}

#[test]
fn the_index_names_each_destination_s_page() {
    let index = super::index(&["slack", "email"]);
    assert!(index.starts_with("# Gallery\n\n"));
    assert!(index.ends_with("\n\n- [slack](slack.md)\n- [email](email.md)\n"));
}

#[test]
fn a_user_agent_shows_herald_s_version_by_its_placeholder_and_no_other_line_changes() {
    let version = herald_core::itself::VERSION;
    assert_eq!(
        super::unversioned_line(format!("    User-Agent: herald/{version} (+x)")),
        "    User-Agent: herald/«version» (+x)"
    );
    assert_eq!(
        super::unversioned_line(format!("    {{\"version\":\"{version}\"}}")),
        format!("    {{\"version\":\"{version}\"}}")
    );
}

#[test]
fn a_block_is_cut_at_its_line_and_character_caps_naming_what_prints_it_all() {
    let lines = |count: usize, wide: usize| vec!["x".repeat(wide); count];
    assert_eq!(clipped(lines(2, 3), "it"), "xxx\nxxx");
    assert_eq!(
        clipped(lines(super::SHOWN_LINES, super::SHOWN_CHARACTERS), "it"),
        lines(super::SHOWN_LINES, super::SHOWN_CHARACTERS).join("\n")
    );
    let cut = clipped(lines(super::SHOWN_LINES + 1, 1), "it");
    assert_eq!(cut.lines().count(), super::SHOWN_LINES + 1);
    assert!(cut.ends_with("\nx\n… cut here; `it` prints it all"));
    let word = |at: usize| {
        format!(
            "{}, {}",
            "x".repeat(at),
            "y".repeat(super::SHOWN_CHARACTERS)
        )
    };
    assert_eq!(
        clipped(vec![word(super::SHOWN_CHARACTERS - 4)], "it"),
        format!(
            "{}, …\n… cut here; `it` prints it all",
            "x".repeat(super::SHOWN_CHARACTERS - 4)
        )
    );
    assert_eq!(
        clipped(vec![word(super::SHOWN_CHARACTERS - 1)], "it"),
        format!(
            "{},…\n… cut here; `it` prints it all",
            "x".repeat(super::SHOWN_CHARACTERS - 1)
        )
    );
}

#[test]
fn an_entry_without_a_sample_is_named_by_its_report_group_or_event() {
    let config = super::previewed_config("slack").unwrap();
    let mut shown =
        herald_flows::preview_samples(&config, herald_flows::Sampling::default()).remove(0);
    assert_eq!(super::entry_name(&shown), "plain");
    assert_eq!(
        super::command("slack", &shown),
        "herald preview --destination slack --kind release --sample plain"
    );
    shown.against = Some(herald_flows::Against::Report("daily".to_owned()));
    assert_eq!(super::entry_name(&shown), "daily");
    assert_eq!(
        super::command("slack", &shown),
        "herald preview --destination slack --report daily"
    );
    shown.against = Some(herald_flows::Against::Group(2));
    assert_eq!(super::entry_name(&shown), "group-of-2");
    shown.against = None;
    assert_eq!(super::entry_name(&shown), "event");
    assert_eq!(
        super::command("slack", &shown),
        "herald preview --destination slack"
    );
}

#[test]
fn a_gallery_config_reads_no_file_and_says_each_mistake() {
    assert_eq!(super::unread("a.md"), Err("a.md is not read".to_owned()));
    let mistaken = super::loaded("version = 1\nbogus = 1\n", &crate::kinds())
        .err()
        .unwrap_or_default();
    assert!(mistaken.contains("herald.toml:2:1 bogus: "), "{mistaken}");
}

#[test]
fn a_destination_that_renders_no_template_has_no_gallery_config() {
    assert_eq!(
        super::previewed_config("herald").err().as_deref(),
        Some("herald renders no template")
    );
}

#[test]
fn the_site_is_each_page_as_html_under_herald_s_stylesheet_its_links_to_pages_relinked() {
    let pages = [
        Page {
            path: INDEX.to_owned(),
            text: "# Gallery\n\n- [slack](slack.md)\n- [elsewhere](https://example.org/a.md)\n"
                .to_owned(),
        },
        Page {
            path: "slack.md".to_owned(),
            text: "# slack\n\n![a drawing](slack/a.svg)\n\n```text\n<b>\n```\n".to_owned(),
        },
        Page {
            path: "slack/a.svg".to_owned(),
            text: "<svg/>".to_owned(),
        },
    ];
    let built = site(&pages).unwrap();
    let paths: Vec<&str> = built.iter().map(|page| page.path.as_str()).collect();
    assert_eq!(
        paths,
        ["index.html", "slack.html", "slack/a.svg", "style.css"]
    );
    assert!(
        built[0]
            .text
            .starts_with("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n")
    );
    assert!(
        built[0].text.contains(
            "<title>herald gallery</title>\n<link rel=\"stylesheet\" href=\"style.css\">"
        )
    );
    assert!(built[0].text.contains("<a href=\"slack.html\">slack</a>"));
    assert!(
        built[0]
            .text
            .contains("<a href=\"https://example.org/a.md\">elsewhere</a>")
    );
    assert!(
        built[1]
            .text
            .contains("<title>herald gallery: slack</title>")
    );
    assert!(
        built[1]
            .text
            .contains("<img src=\"slack/a.svg\" alt=\"a drawing\" />")
    );
    assert!(built[1].text.contains("&lt;b>"));
    assert_eq!(built[2], pages[2]);
    assert!(!built.iter().any(|page| page.text.contains("<script")));
}

#[test]
fn the_site_s_index_alone_ends_in_a_link_to_the_decisions() {
    let pages = [
        Page {
            path: INDEX.to_owned(),
            text: "# Gallery\n".to_owned(),
        },
        Page {
            path: "slack.md".to_owned(),
            text: "# slack\n".to_owned(),
        },
    ];
    let built = site(&pages).unwrap();
    assert!(built[0].text.ends_with(
        "<p><a href=\"decisions.html\">herald's decisions</a>: every architecture decision record, by number, title and status.</p>\n</body>\n</html>\n"
    ));
    assert!(!built[1].text.contains("decisions.html"));
}

#[test]
fn a_page_its_markdown_cannot_be_read_from_is_named_with_why() {
    let refused = site(&[Page {
        path: "broken.md".to_owned(),
        text: "[a]: b\n---\ntext\n---\n".to_owned(),
    }]);
    assert_eq!(
        refused,
        Err("broken.md: line 2: a line that underlines nothing comes before text with an underline of its own".to_owned())
    );
}
