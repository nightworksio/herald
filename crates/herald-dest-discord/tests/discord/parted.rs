//! How many messages an announcement is posted in, what each holds, and what
//! a step's answer means.

use herald_core::{
    Announcement, Button, Chore, Declined, Delivery, Entry, Facts, Mentions, RoleId, Room, Sent,
    Step, Symbols, Title, chunk,
};
use herald_dest_discord::{
    Credential, DestinationOptions, Discord, DiscordKind, DiscordMarkers, MARKUP, RouteOptions,
    Subscribe, profile,
};
use herald_kinds::{DestinationKind, Fault, Reached};
use herald_ports::Markers;
use herald_testing::ScriptedHttp;
use herald_testing::sample::{self, announcement, marker};
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

const CHANNEL: &str = "1566184281406177531";
const POST: &str = "1566200000000000001";
const ROLE: &str = "1566190000000000001";

fn route(forum: bool) -> RouteOptions {
    RouteOptions {
        channel: Some(CHANNEL.to_owned()),
        forum,
        ..RouteOptions::default()
    }
}

fn routed(route: RouteOptions) -> Discord {
    let token = Secret::named("HERALD_DISCORD_TOKEN", "test-token");
    Discord::new(Credential::Bot(token), route, None)
}

fn bot() -> Discord {
    routed(route(false))
}

fn webhook(forum: bool) -> Discord {
    let url = "https://discord.com/api/webhooks/1/hook";
    Discord::new(
        Credential::Webhook(Secret::named("HERALD_DISCORD_WEBHOOK", url)),
        RouteOptions {
            forum,
            ..RouteOptions::default()
        },
        None,
    )
}

fn in_two() -> Announcement {
    sample::in_two(profile(true, false).limits.text)
}

fn delivery() -> Delivery {
    sample::delivery(ROLE)
}

/// The sample's record once its post landed.
fn posted() -> Entry {
    let facts = Facts {
        message: Some(POST.to_owned()),
        ..Facts::default()
    };
    Entry::new(announcement().key).landed(Step::Post, facts)
}

fn asked(discord: &Discord, step: &Step, shown: &Announcement, delivery: &Delivery) -> Value {
    let request = discord.request(step, shown, delivery, &posted()).unwrap();
    serde_json::from_slice(&request.body).unwrap()
}

fn first(discord: &Discord, shown: &Announcement) -> Value {
    asked(discord, &Step::Post, shown, &delivery())
}

/// What `step` records where Discord answers it with `status` and `body`.
fn answered(discord: &Discord, step: &Step, status: u16, body: &Value) -> Sent {
    let response = Response::new(status, Headers::new(), body.to_string().into_bytes());
    let http = ScriptedHttp::new(vec![response]);
    pollster::block_on(discord.send(&http, step, &announcement(), &delivery(), &posted())).unwrap()
}

/// The text of the message `index` that `body` posts.
fn text(body: &Value, index: u32) -> &str {
    match index {
        0 => &body["embeds"][0]["description"],
        _ => &body["content"],
    }
    .as_str()
    .unwrap_or_default()
}

/// Bodies of the shapes a release's notes take, each longer than a first
/// message, and one as long as each message may be.
fn bodies() -> Vec<String> {
    let link = format!("https://example.org/{}", "a".repeat(700));
    let limits = profile(true, false).limits;
    let table = "| `a_b` | reads *all* of [it](https://example.org/a_b) |\n".repeat(80);
    let code = "let a = b * c;\n".repeat(300);
    let mut bodies = vec![
        String::new(),
        "## Added\n\n- the gate\n".to_owned(),
        "word ".repeat(1_300),
        "one line\\\n".repeat(500),
        "- [x] an *item*, `code` and a [link](https://example.org/a_b)\n".repeat(80),
        "1. an item\n   - nested *deep*\n     - and deeper\n".repeat(90),
        "> quoted **words** by @octocat\n>\n".repeat(150),
        "\u{e9}\u{1f600}\u{1f469}\u{200d}\u{1f467} \u{65e5}\u{672c}\u{8a9e}\u{3002} ".repeat(450),
        format!("[a link]({link}) and <{link}>\n\n").repeat(4),
        "@octocat fixed #12 in https://github.com/o/r/pull/12 (_thanks_)\n".repeat(80),
        "a\\*b \\_c\\_ &amp; 5 * 3 * 2 <@123> <@&456> @everyone\n".repeat(90),
        format!("| Name | What it does |\n| --- | --- |\n{table}"),
        format!("before\n\n```rust\n{code}```\n\nafter\n"),
    ];
    for over in [0, 1] {
        bodies.push("a".repeat(limits.text + limits.followup + over));
    }
    bodies
}

#[test]
fn every_message_holds_the_part_herald_s_own_cut_gives_it() {
    let limits = profile(true, false).limits;
    let room = Room {
        measure: profile(true, false).measure,
        first: limits.text,
        rest: limits.followup,
    };
    for markdown in bodies() {
        let shown = Announcement {
            markdown,
            ..announcement()
        };
        let own = chunk(&shown.markdown, MARKUP, room);
        let about: String = shown.markdown.chars().take(60).collect();
        let discord = bot();
        let parts = Reached::new(discord.clone()).parts(&shown, &delivery());
        assert_eq!(parts, u32::try_from(own.len()).unwrap(), "{about:?}");
        for (index, part) in (0..parts).zip(&own) {
            let step = match index {
                0 => Step::Post,
                index => Step::Chunk(index),
            };
            assert_eq!(
                text(&asked(&discord, &step, &shown, &delivery()), index),
                part.body(),
                "{about:?} {index}"
            );
        }
    }
}

#[test]
fn a_bot_and_a_webhook_post_the_same_messages_to_a_channel_and_a_forum() {
    let shown = in_two();
    for discord in [bot(), routed(route(true)), webhook(false), webhook(true)] {
        assert_eq!(Reached::new(discord.clone()).parts(&shown, &delivery()), 2);
        let first = first(&discord, &shown);
        let filled = "a".repeat(profile(true, false).limits.text);
        assert_eq!(text(first.get("message").unwrap_or(&first), 0), &filled);
        let second = asked(&discord, &Step::Chunk(1), &shown, &delivery());
        assert_eq!(text(&second, 1), "- the gate");
    }
}

#[test]
fn a_message_is_sent_once_a_run_under_a_nonce_no_longer_than_discord_takes() {
    let request = |discord: &Discord, step: &Step| {
        let request = discord
            .request(step, &in_two(), &delivery(), &posted())
            .unwrap();
        let body: Value = serde_json::from_slice(&request.body).unwrap();
        (
            request.repeats(),
            body["nonce"].clone(),
            body["enforce_nonce"].clone(),
        )
    };
    assert_eq!(
        request(&bot(), &Step::Post),
        (false, json!("da765393824b2f92d4e0df694"), json!(true))
    );
    assert_eq!(
        request(&bot(), &Step::Chunk(1)),
        (false, json!("5b96fb84465ead32a076c69d8"), json!(true))
    );
    for discord in [webhook(false), routed(route(true))] {
        assert_eq!(
            request(&discord, &Step::Post),
            (false, Value::Null, Value::Null)
        );
    }
}

#[test]
fn mentions_past_what_a_message_holds_are_mentioned_after_it() {
    let roles: Vec<RoleId> = (0..101)
        .map(|index| RoleId::new(format!("15661900000000{index:05}")))
        .collect();
    let mentioning = Delivery {
        mentions: Mentions {
            roles: roles.clone(),
            ..Mentions::default()
        },
        ..delivery()
    };
    let shown = announcement();
    let discord = Reached::new(bot());
    let parts = discord.parts(&shown, &mentioning);
    assert_eq!(discord.parts(&shown, &delivery()), 1);
    assert!(parts > 1);
    let mut allowed = Vec::new();
    for index in 0..parts {
        let step = match index {
            0 => Step::Post,
            index => Step::Chunk(index),
        };
        let body = asked(&bot(), &step, &shown, &mentioning);
        let content = body["content"].as_str().unwrap();
        assert!(content.chars().count() <= profile(true, false).limits.followup);
        for role in body["allowed_mentions"]["roles"].as_array().unwrap() {
            let role = role.as_str().unwrap().to_owned();
            assert!(content.contains(&format!("<@&{role}>")));
            allowed.push(role);
        }
    }
    let roles: Vec<&str> = roles.iter().map(RoleId::as_str).collect();
    assert_eq!(allowed, roles);
}

#[test]
fn a_role_named_twice_is_mentioned_once() {
    let mut twice = delivery();
    twice.mentions.roles = vec![RoleId::new(ROLE), RoleId::new(ROLE)];
    let body = asked(&bot(), &Step::Post, &announcement(), &twice);
    assert_eq!(body["content"], json!(format!("<@&{ROLE}>")));
    assert_eq!(body["allowed_mentions"]["roles"], json!([ROLE]));
}

#[test]
fn a_user_whose_id_is_no_snowflake_is_not_mentioned() {
    let shown = Announcement {
        mentioned: vec!["ada".to_owned(), "423456789012345678".to_owned()],
        ..announcement()
    };
    let body = first(&bot(), &shown);
    assert_eq!(
        body["content"],
        json!(format!("<@&{ROLE}> <@423456789012345678>"))
    );
}

#[test]
fn a_post_that_mentions_no_one_and_says_nothing_holds_its_embed_alone() {
    let shown = Announcement {
        markdown: String::new(),
        buttons: Vec::new(),
        ..announcement()
    };
    let body = asked(&webhook(false), &Step::Post, &shown, &Delivery::default());
    assert_eq!(body.get("content"), None);
    assert_eq!(body["embeds"][0].get("description"), None);
    assert_eq!(body["embeds"][0]["title"], json!(shown.title.plain()));
    assert_eq!(body["allowed_mentions"], json!({ "parse": [] }));
}

#[test]
fn a_thread_is_named_as_discord_takes_a_name() {
    let named = |thread: &str| Announcement {
        thread: Some(thread.to_owned()),
        ..announcement()
    };
    let long = format!("{}\u{2026}", "n".repeat(99));
    for (thread, name) in [
        ("a\nb\u{7}c", "abc"),
        (&"n".repeat(100), &*"n".repeat(100)),
        (&"n".repeat(101), &long),
    ] {
        let shown = named(thread);
        for (discord, step, member) in [
            (bot(), Step::OpenThread, "name"),
            (routed(route(true)), Step::Post, "name"),
            (webhook(true), Step::Post, "thread_name"),
        ] {
            let body = asked(&discord, &step, &shown, &delivery());
            assert_eq!(body[member], json!(name), "{step:?}");
        }
    }
    for (title, name) in [("the title", "the title"), (" ", "php-mutation-gate")] {
        let shown = Announcement {
            title: Title::new(title),
            ..named(" \u{7}")
        };
        let body = asked(&bot(), &Step::OpenThread, &shown, &delivery());
        assert_eq!(body["name"], json!(name));
    }
    let shown = named("its own");
    assert_eq!(
        first(&routed(route(true)), &shown)["message"]["embeds"][0]["title"],
        json!(shown.title.plain())
    );
    assert_eq!(first(&webhook(false), &shown).get("thread_name"), None);
}

#[test]
fn a_post_of_a_blank_title_is_titled_by_its_project() {
    let blank = Announcement {
        title: Title::new(" "),
        ..announcement()
    };
    assert_eq!(
        first(&bot(), &blank)["embeds"][0]["title"],
        json!("php-mutation-gate")
    );
}

/// The labels, ids and links of the buttons of `body`.
fn buttons(body: &Value) -> Vec<Value> {
    body["components"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|row| row["components"].as_array().unwrap())
        .cloned()
        .collect()
}

#[test]
fn links_past_what_a_message_shows_or_no_button_takes_follow_its_mentions() {
    let link = |name: &str, url: &str| Button {
        name: name.to_owned(),
        label: None,
        url: url.to_owned(),
    };
    let mut many = announcement();
    many.buttons = (0..26)
        .map(|index| {
            link(
                &format!("link_{index}"),
                &format!("https://example.org/{index}"),
            )
        })
        .collect();
    let body = first(&bot(), &many);
    assert_eq!(buttons(&body).len(), 25);
    let mention = format!("<@&{ROLE}>");
    assert_eq!(
        body["content"],
        json!(format!("{mention}\n\n<https://example.org/25>"))
    );
    let body = first(&subscribing(false), &many);
    let shown = buttons(&body);
    assert_eq!(shown.len(), 25);
    assert_eq!(shown[23]["url"], json!("https://example.org/23"));
    assert_eq!(shown[24]["style"], json!(2));
    assert_eq!(
        body["content"],
        json!(format!(
            "{mention}\n\n<https://example.org/24>\n\n<https://example.org/25>"
        ))
    );
    let mut mailed = announcement();
    mailed.buttons = vec![link("mail", "mailto:a@example.org")];
    let body = first(&bot(), &mailed);
    assert_eq!(buttons(&body), Vec::<Value>::new());
    assert_eq!(
        body["content"],
        json!(format!("{mention}\n\n<mailto:a@example.org>"))
    );
}

#[test]
fn a_post_leading_to_no_web_address_is_not_sent() {
    let shown = Announcement {
        link: Some("mailto:a@example.org".to_owned()),
        ..announcement()
    };
    let http = ScriptedHttp::new(Vec::new());
    let sent =
        pollster::block_on(bot().send(&http, &Step::Post, &shown, &delivery(), &posted())).unwrap();
    assert!(
        matches!(&sent, Sent::Refused(why) if why.contains("link")),
        "{sent:?}"
    );
}

#[test]
fn a_post_that_leads_nowhere_has_no_link() {
    let shown = Announcement {
        link: None,
        ..announcement()
    };
    let embed = &first(&bot(), &shown)["embeds"][0];
    assert_eq!(embed.get("url"), None);
    assert_eq!(embed["title"], json!(shown.title.plain()));
}

#[test]
fn a_thread_that_is_no_discord_id_is_not_kept_house_in() {
    let http = ScriptedHttp::new(Vec::new());
    assert_eq!(
        pollster::block_on(bot().housekeep(&http, Chore::Archive, "general")).unwrap(),
        Sent::Refused(Declined::Malformed("Discord thread id").to_string())
    );
}

#[test]
fn an_unpinning_discord_never_answers_is_not_recorded() {
    let http = ScriptedHttp::new(Vec::new());
    let shown = Announcement {
        replaces: Some("1566200000000000009".to_owned()),
        ..announcement()
    };
    pollster::block_on(bot().send(&http, &Step::Unpin, &shown, &delivery(), &posted()))
        .unwrap_err();
}

#[test]
fn a_forum_in_a_server_that_is_no_discord_id_has_no_pins_read() {
    let forum = r#"{"id":"1566184281406177531","guild_id":"general"}"#;
    let answers = [r#"{"id":"9"}"#, forum]
        .map(|body| Response::new(200, Headers::new(), body.as_bytes().to_vec()));
    let http = ScriptedHttp::new(answers.to_vec());
    let shown = Announcement {
        replaces: None,
        ..announcement()
    };
    let sent = pollster::block_on(routed(route(true)).send(
        &http,
        &Step::Unpin,
        &shown,
        &delivery(),
        &posted(),
    ));
    assert_eq!(
        sent.unwrap(),
        Sent::Refused("Discord: an id is not one the vendor gives or writes".to_owned())
    );
}

fn subscribed(forum: bool) -> RouteOptions {
    RouteOptions {
        subscribe: Some(Subscribe {
            role: ROLE.to_owned(),
            button: true,
        }),
        ..route(forum)
    }
}

fn subscribing(forum: bool) -> Discord {
    routed(subscribed(forum))
}

fn of(project: &str) -> Announcement {
    Announcement {
        project: project.to_owned(),
        ..announcement()
    }
}

#[test]
fn a_subscribe_button_names_its_project_after_the_links_whatever_it_is_called() {
    let edit = Step::Edit {
        revision: "r".to_owned(),
        part: 0,
    };
    for project in [
        "php-mutation-gate",
        "nightworksio/herald",
        "my app",
        "日本語",
    ] {
        let shown = of(project);
        let own = json!({
            "type": 2,
            "style": 2,
            "label": "Subscribe",
            "custom_id": format!("herald:subscribe:{project}"),
        });
        for step in [&Step::Post, &edit] {
            let body = asked(&subscribing(false), step, &shown, &delivery());
            let buttons = buttons(&body);
            assert_eq!(buttons.len(), 3);
            assert_eq!(buttons[2], own, "{step:?}");
        }
        let body = first(&subscribing(true), &shown);
        assert_eq!(buttons(&body["message"])[2], own);
    }
    let unnamed = of(&"p".repeat(84));
    assert_eq!(buttons(&first(&subscribing(false), &unnamed)).len(), 2);
    let url = Secret::named("HOOK", "https://discord.com/api/webhooks/1/hook");
    let hook = Discord::new(Credential::Webhook(url), subscribed(false), None);
    assert_eq!(buttons(&first(&hook, &announcement())).len(), 2);
}

#[test]
fn a_step_discord_says_is_done_already_is_done() {
    let crossposted = json!({ "code": 40033, "message": "Already crossposted" });
    assert!(matches!(
        answered(&bot(), &Step::Crosspost, 400, &crossposted),
        Sent::Landed(facts) if facts.message.as_deref() == Some(POST)
    ));
    let opened = json!({ "code": 160_004, "message": "Already has a thread" });
    assert!(matches!(
        answered(&bot(), &Step::OpenThread, 400, &opened),
        Sent::Landed(facts) if facts.thread.as_deref() == Some(POST)
    ));
    let other = json!({ "code": 50035, "message": "Invalid Form Body" });
    for step in [Step::Crosspost, Step::OpenThread, Step::Pin] {
        assert!(
            matches!(answered(&bot(), &step, 400, &other), Sent::Refused(_)),
            "{step:?}"
        );
    }
}

#[test]
fn a_message_already_gone_is_deleted_and_not_edited_or_pinned() {
    let gone = json!({ "code": 10008, "message": "Unknown Message" });
    for status in [404, 410] {
        assert_eq!(
            answered(&bot(), &Step::Delete(0), status, &gone),
            Sent::Landed(Facts::default())
        );
        assert!(matches!(
            answered(&bot(), &Step::Pin, status, &gone),
            Sent::Refused(_)
        ));
    }
    let lacking = json!({ "code": 50013, "message": "Missing Permissions" });
    assert!(matches!(
        answered(&bot(), &Step::Delete(0), 403, &lacking),
        Sent::Refused(_)
    ));
}

#[test]
fn posts_that_cannot_be_read_are_not_read_as_none() {
    let answer = |body: &str| Response::new(200, Headers::new(), body.as_bytes().to_vec());
    for listed in ["", "{}", "not json"] {
        let http = ScriptedHttp::new(vec![answer(r#"{"id":"9"}"#), answer(listed)]);
        let discord = bot();
        let read = DiscordMarkers::new(&discord, http);
        assert_eq!(
            pollster::block_on(read.entry(&announcement().key, &marker()))
                .unwrap_err()
                .to_string(),
            "the destination's posts could not be read: Discord's answer could not be read",
            "{listed:?}"
        );
    }
}

#[test]
fn a_channel_that_names_nothing_sends_nothing_and_counts_one_message() {
    let http = ScriptedHttp::new(Vec::new());
    let nowhere = routed(RouteOptions {
        channel: Some("general".to_owned()),
        ..RouteOptions::default()
    });
    let sent = pollster::block_on(nowhere.send(
        &http,
        &Step::Post,
        &announcement(),
        &delivery(),
        &Entry::new(announcement().key),
    ));
    assert_eq!(
        sent.unwrap(),
        Sent::Refused(
            "Discord: the channel, the room or the topic is not one the vendor names".to_owned()
        )
    );
    assert_eq!(Reached::new(nowhere).parts(&in_two(), &delivery()), 1);
    assert_eq!(Reached::new(bot()).parts(&in_two(), &delivery()), 2);
}

#[test]
fn a_destination_s_symbols_are_written_and_checked_when_its_table_is_read() {
    let options = |table: Value| -> DestinationOptions { serde_json::from_value(table).unwrap() };
    let table = |symbols: Value| options(json!({ "token": { "secret": "S" }, "symbols": symbols }));
    let checked = |symbols: Value| DiscordKind::checked(table(symbols), &|_| Ok(String::new()));
    let (spelled, faults) = checked(json!({ "done": "✅" })).unwrap();
    assert_eq!(faults, []);
    assert_eq!(bot().profile().symbols, Symbols::DEFAULT);
    let spelling = bot().spelling(spelled.symbols.unwrap());
    let ticked = Announcement {
        markdown: "- [x] done\n".to_owned(),
        ..announcement()
    };
    let description = |discord: &Discord| {
        let body = first(discord, &ticked);
        body["embeds"][0]["description"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert!(description(&spelling).contains('✅'));
    assert!(!description(&bot()).contains('✅'));
    assert_eq!(
        checked(json!({ "done": "x" })).unwrap().1,
        [Fault::at(
            "symbols",
            "done or todo holds a character that could be read as markup or a word in a Discord post; give a symbol, such as \"☑\", or \"-\", \"*\", \"+\" or \"_\""
        )]
    );
}
