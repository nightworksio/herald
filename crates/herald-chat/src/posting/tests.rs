use herald_core::{Announcement, Button, Title, Wording};
use herald_testing::sample;
use lunarlight_chat::{Kind, MOST_BUTTONS, MOST_DISCORD_BUTTON_URL_CHARS, Post, Vendor};

use super::{leading, linked, post, web};

fn button(name: &str, url: &str) -> Button {
    Button {
        name: name.to_owned(),
        label: None,
        url: url.to_owned(),
    }
}

fn with(links: &[Button], room: usize) -> Post {
    on(Vendor::Discord, links, room)
}

fn on(vendor: Vendor, links: &[Button], room: usize) -> Post {
    let post = Post::new("t", "m").unwrap();
    linked(post, links, &Wording::default(), (vendor, room))
}

#[test]
fn a_post_holds_the_title_and_the_whole_markdown_and_nothing_a_destination_adds() {
    let announcement = sample::announcement();
    let post = post(&announcement).unwrap();
    assert_eq!(post.title(), announcement.title.plain());
    assert_eq!(post.markdown(), announcement.markdown);
    assert_eq!((post.marked_as(), post.routed_as()), (None, None));
    assert_eq!((post.link_url(), post.footer_text()), (None, None));
    assert_eq!((post.buttons(), post.mentions()), (&[][..], &[][..]));
}

#[test]
fn a_blank_title_is_the_project_and_neither_is_refused() {
    let blank = Announcement {
        title: Title::new(" \n"),
        ..sample::announcement()
    };
    assert_eq!(post(&blank).unwrap().title(), "php-mutation-gate");
    let unnamed = Announcement {
        project: String::new(),
        ..blank
    };
    assert_eq!(post(&unnamed).unwrap_err().reason(), Kind::NoTitle);
}

#[test]
fn a_url_is_written_with_its_scheme_lowercase_and_what_could_end_a_link_encoded() {
    for (url, written) in [
        ("https://example.org/a?b=c", "https://example.org/a?b=c"),
        ("HTTPS://Example.org/é", "https://Example.org/%C3%A9"),
        (
            "http://example.org/(a)<b>",
            "http://example.org/%28a%29%3Cb%3E",
        ),
        ("nowhere", "nowhere"),
    ] {
        assert_eq!(web(url), written);
    }
}

#[test]
fn a_post_leads_where_it_is_written_or_else_encoded() {
    let led = |url: &str| leading(Post::new("t", "m").unwrap(), url);
    for (url, written) in [
        ("https://example.org/r?a=(b)", "https://example.org/r?a=(b)"),
        ("HTTPS://example.org/é", "https://example.org/%C3%A9"),
    ] {
        assert_eq!(led(url).unwrap().link_url(), Some(written));
    }
    assert_eq!(led("nowhere").unwrap_err().reason(), Kind::BadLink);
}

#[test]
fn each_link_is_a_button_leading_where_it_is_written_or_else_encoded() {
    let post = with(
        &[
            button("release", "https://example.org/r?a=(b)"),
            button("docs", "https://example.org/é"),
        ],
        MOST_BUTTONS,
    );
    let buttons: Vec<_> = post
        .buttons()
        .iter()
        .map(|button| (button.label(), button.url().unwrap()))
        .collect();
    assert_eq!(
        buttons,
        [
            ("Release", "https://example.org/r?a=(b)"),
            ("docs", "https://example.org/%C3%A9"),
        ]
    );
    assert_eq!(post.footer_text(), None);
}

#[test]
fn a_link_past_the_room_or_longer_than_a_button_takes_is_shown_in_the_footer() {
    let base = "https://example.org/";
    let long = |length: usize| format!("{base}{}", "a".repeat(length - base.len()));
    let held = with(&[button("a", &long(MOST_DISCORD_BUTTON_URL_CHARS))], 1);
    assert_eq!((held.buttons().len(), held.footer_text()), (1, None));
    let far = long(MOST_DISCORD_BUTTON_URL_CHARS + 1);
    let post = with(
        &[
            button("far", &far),
            button("near", "https://example.org/1"),
            button("past", "https://example.org/2"),
        ],
        1,
    );
    assert_eq!(post.buttons().len(), 1);
    assert_eq!(post.buttons()[0].label(), "near");
    assert_eq!(
        post.footer_text(),
        Some(format!("<{far}>\n\n<https://example.org/2>").as_str())
    );
    let grown = format!("{base}{}", "\u{e9}".repeat(200));
    let post = with(&[button("grown", &grown)], 1);
    assert_eq!(post.buttons().len(), 0);
    assert_eq!(
        post.footer_text(),
        Some(format!("<{}>", web(&grown)).as_str())
    );
    let unbounded = on(Vendor::Teams, &[button("far", &far)], 1);
    assert_eq!(unbounded.buttons()[0].url(), Some(far.as_str()));
    assert_eq!(unbounded.footer_text(), None);
}
