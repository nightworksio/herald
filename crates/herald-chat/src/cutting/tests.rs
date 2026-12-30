use herald_core::{
    Bullet, ChatProfile, Escape, Features, Heading, Limits, Links, Markup, Measure, MentionStyle,
    Pins, Profile, Room, Symbols, Threads, chunk,
};
use lunarlight_chat::{Button, Kind, Mention, Post, Style, Target, Vendor};
use lunarlight_secret::Secret;

use super::{Cuts, cut, held, limits};

const MARKUP: Markup = Markup {
    chat: ChatProfile::new(Escape::Backslash, Links::Shown)
        .heading(Heading::Wrapped("**"))
        .emphasis("_")
        .strong("**")
        .targets_as_written(),
    bullet: Bullet::Fixed,
};

const PROFILE: Profile = Profile {
    markup: MARKUP,
    measure: Measure::Bytes,
    limits: Limits {
        title: 12,
        text: 60,
        followup: 40,
        thread_name: 12,
    },
    features: Features {
        threads: Threads::None,
        crosspost: false,
        pins: Pins::None,
        reads_back: false,
        edits: false,
        mentions: MentionStyle::None,
        people: false,
        interactions: false,
    },
    symbols: Symbols::DEFAULT,
};

fn target() -> Target {
    Target::teams_bot(
        "https://service.example",
        Secret::stand_in("TOKEN"),
        "19:a@thread.tacv2",
    )
    .unwrap()
    .limits(limits(&PROFILE))
}

fn texts(markdown: &str, profile: &Profile) -> Vec<String> {
    let thread = cut(&target(), &Post::new("t", markdown).unwrap(), profile).unwrap();
    (0..thread.len())
        .filter_map(|index| thread.text(index).map(ToOwned::to_owned))
        .collect()
}

#[test]
fn a_post_is_cut_where_herald_s_own_cut_ends_each_part_however_many_there_are() {
    let bodies = [
        String::new(),
        "one line".to_owned(),
        "word ".repeat(400),
        "x".repeat(700),
        "- [x] a *task* and a [link](https://example.org/a_b)\n".repeat(30),
        "1. ~~~\n- *a* ".repeat(20),
        "é😀 ".repeat(90),
    ];
    for body in &bodies {
        let room = Room {
            measure: Measure::Bytes,
            first: PROFILE.limits.text,
            rest: PROFILE.limits.followup,
        };
        let own: Vec<String> = chunk(body, MARKUP, room)
            .iter()
            .map(|part| part.body().to_owned())
            .collect();
        assert_eq!(texts(body, &PROFILE), own, "{body:.40}");
    }
    assert!(texts(&bodies[2], &PROFILE).len() > lunarlight_chat::MOST_PARTS);
}

#[test]
fn a_post_mentions_more_than_lunarlight_s_own_bound() {
    let post =
        (0..=lunarlight_chat::MOST_MENTIONS).fold(Post::new("t", "m").unwrap(), |post, user| {
            let id = format!("00000000-0000-0000-0000-{user:012x}");
            post.mention(Mention::user(&id).named("a"))
        });
    assert_eq!(
        cut(&target(), &post, &PROFILE).unwrap().mentioned(0).len(),
        lunarlight_chat::MOST_MENTIONS + 1
    );
}

#[test]
fn a_title_is_shortened_to_the_profile_s_limit_and_the_symbols_are_the_profile_s() {
    let long = Post::new("a title far too long", "- [x] a").unwrap();
    let spelled = Profile {
        symbols: Symbols {
            done: '✅',
            ..Symbols::DEFAULT
        },
        ..PROFILE
    };
    let thread = cut(&target(), &long, &spelled).unwrap();
    assert_eq!(thread.title(), "a title f…");
    assert_eq!(thread.text(0), Some("- ✅ a"));
}

#[test]
fn what_is_never_cut_and_does_not_fit_is_refused_and_so_is_a_symbol_not_held() {
    let narrow = target().limits(limits(&PROFILE).message(400));
    let post = Post::new("t", "m")
        .unwrap()
        .button(Button::action(&"l".repeat(75), &"i".repeat(100), Style::Secondary).unwrap());
    assert_eq!(
        cut(&narrow, &post, &PROFILE).unwrap_err().reason(),
        Kind::TooNarrow
    );
    let unheld = Profile {
        symbols: Symbols {
            rule: '#',
            ..Symbols::DEFAULT
        },
        ..PROFILE
    };
    assert_eq!(
        cut(&target(), &Post::new("t", "m").unwrap(), &unheld)
            .unwrap_err()
            .reason(),
        Kind::BadProfile
    );
}

#[test]
fn a_symbol_a_vendor_could_read_as_markup_is_named_with_one_to_give_instead() {
    let default = Symbols::DEFAULT;
    assert_eq!(held(Vendor::Teams, MARKUP, default), Ok(()));
    let bulleted = Markup {
        bullet: Bullet::Symbol('•'),
        ..MARKUP
    };
    let said = |key: &str, instead: char| {
        Err(format!(
            "{key} holds a character that could be read as markup or a word in a Microsoft Teams post; give a symbol, such as \"{instead}\", or \"-\", \"*\", \"+\" or \"_\""
        ))
    };
    for (markup, symbols, refused) in [
        (
            MARKUP,
            Symbols {
                done: 'x',
                ..default
            },
            said("done or todo", '☑'),
        ),
        (
            MARKUP,
            Symbols {
                todo: '@',
                ..default
            },
            said("done or todo", '☑'),
        ),
        (
            MARKUP,
            Symbols {
                rule: '#',
                ..default
            },
            said("rule", '─'),
        ),
        (
            bulleted,
            Symbols {
                bullet: Some('>'),
                ..default
            },
            said("bullet", '•'),
        ),
        (
            MARKUP,
            Symbols {
                bullet: Some('>'),
                ..default
            },
            Ok(()),
        ),
        (
            MARKUP,
            Symbols {
                done: '✅',
                todo: '-',
                rule: '*',
                ..default
            },
            Ok(()),
        ),
        (
            Markup {
                chat: MARKUP.chat.emphasis("@"),
                ..MARKUP
            },
            default,
            Err("the profile's emphasis mark is not one held".to_owned()),
        ),
    ] {
        assert_eq!(held(Vendor::Teams, markup, symbols), refused, "{symbols:?}");
    }
}

/// Which of `symbols` each vendor takes in none of the places a config sets
/// one, in its own markup.
fn untaken(symbols: &str) -> String {
    let each = [
        Vendor::Teams,
        Vendor::Slack,
        Vendor::Discord,
        Vendor::Matrix,
    ]
    .map(|vendor| {
        let markup = Markup {
            chat: vendor.profile(),
            bullet: Bullet::Symbol('•'),
        };
        let default = Symbols::DEFAULT;
        assert_eq!(held(vendor, markup, default), Ok(()), "{vendor}");
        symbols
            .chars()
            .filter(|&symbol| {
                let places = [
                    Symbols {
                        done: symbol,
                        ..default
                    },
                    Symbols {
                        todo: symbol,
                        ..default
                    },
                    Symbols {
                        rule: symbol,
                        ..default
                    },
                    Symbols {
                        bullet: Some(symbol),
                        ..default
                    },
                ]
                .map(|symbols| held(vendor, markup, symbols).is_err());
                assert_eq!(places, [places[0]; 4], "{vendor} {symbol:?}");
                places[0]
            })
            .collect::<String>()
    });
    assert_eq!(each, std::array::from_fn(|_| each[0].clone()));
    let [refused, ..] = each;
    refused
}

#[test]
fn every_vendor_takes_the_same_symbols() {
    let (letters, others): (String, String) = (' '..='~').partition(char::is_ascii_alphanumeric);
    assert_eq!(untaken(&letters), letters);
    assert_eq!(untaken(&others), r##"!"#$&'()/:<>@[\]`{|}~"##);
    assert_eq!(untaken("☑☐─•✅✔✗⬜→–—·§°≈★🎉"), "");
    assert_eq!(untaken("é€…「￮＠≠\u{202e}"), "é€…「￮＠≠\u{202e}");
}

#[test]
fn a_post_is_cut_once_until_it_its_target_or_its_profile_is_another() {
    let cuts = Cuts::default();
    let post = |markdown: &str| Post::new("t", markdown).unwrap();
    let first = cuts.cut(&target(), post("one"), &PROFILE).unwrap();
    assert_eq!(*first, cut(&target(), &post("one"), &PROFILE).unwrap());
    let again = cuts.clone().cut(&target(), post("one"), &PROFILE).unwrap();
    assert!(std::sync::Arc::ptr_eq(&first, &again));

    let edited = cuts.cut(&target(), post("two"), &PROFILE).unwrap();
    assert_eq!(edited.text(0), Some("two"));
    let long = "a word ".repeat(20);
    let whole = cuts.cut(&target(), post(&long), &PROFILE).unwrap();
    let narrow = target().limits(limits(&PROFILE).first(20).rest(20));
    let shorter = cuts.cut(&narrow, post(&long), &PROFILE).unwrap();
    assert!(shorter.len() > whole.len());
    let listed = cuts.cut(&target(), post("- [x] a"), &PROFILE).unwrap();
    let marked = Profile {
        symbols: Symbols {
            done: '\u{2714}',
            ..Symbols::DEFAULT
        },
        ..PROFILE
    };
    let spelled = cuts.cut(&target(), post("- [x] a"), &marked).unwrap();
    assert_ne!(listed.text(0), spelled.text(0));
}

#[test]
fn a_post_that_cannot_be_cut_is_not_remembered() {
    let cuts = Cuts::default();
    let narrow = target().limits(limits(&PROFILE).message(1));
    let refused = |cuts: &Cuts| {
        cuts.cut(&narrow, Post::new("t", "one").unwrap(), &PROFILE)
            .unwrap_err()
            .reason()
    };
    assert_eq!(refused(&cuts), Kind::TooNarrow);
    assert_eq!(refused(&cuts), Kind::TooNarrow);
    assert!(
        cuts.cut(&target(), Post::new("t", "one").unwrap(), &PROFILE)
            .is_ok()
    );
}

#[test]
fn what_a_destination_last_cut_tells_no_two_apart_and_is_never_shown() {
    let cuts = Cuts::default();
    cuts.cut(&target(), Post::new("t", "a body").unwrap(), &PROFILE)
        .unwrap();
    assert_eq!(cuts, Cuts::default());
    assert_eq!(format!("{cuts:?}"), "Cuts { .. }");
}
