//! A route's `act`, `confirm`, `snooze`, `offer_lasts`, `act_says_login`
//! and `act_line`, and `[people]`: the buttons a post carries that act, the
//! line a press's step is told in, and the people a press is tied to, every
//! mistake named by key (ADR-0098, ADR-0105, ADR-0108).

use std::fmt::Write as _;

use herald_config::{Config, MOST_PEOPLE, load};
use herald_core::{Act, ActLine, Confirm, DestinationName, OFFER_LASTS, SNOOZE};
use jiff::SignedDuration;

const DESTINATIONS: &str = r#"
[destinations.slack]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
team = "T0123456789"

[destinations.slack.interactions]
signing = { secret = "HERALD_SLACK_SIGNING" }

[destinations.discord]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.discord.interactions]
application = "123456789012345678"
key = "«key»"
guild = "323456789012345678"

[destinations.unteamed]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }

[destinations.unteamed.interactions]
signing = { secret = "HERALD_SLACK_SIGNING" }

[destinations.hooked]
kind = "slack"
webhook = { secret = "HERALD_SLACK_WEBHOOK" }

[destinations.silent]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
team = "T0123456789"

[destinations.serverless]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.serverless.interactions]
application = "123456789012345678"
key = "«key»"

[destinations.unheard]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }

[destinations.matrix]
kind = "matrix"
homeserver = "https://matrix.example"
token = { secret = "HERALD_MATRIX_TOKEN" }

[destinations.discord-hook]
kind = "discord"
webhook = { secret = "HERALD_DISCORD_WEBHOOK" }

[destinations.teams]
kind = "teams"
app_id = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
app_password = { secret = "HERALD_TEAMS_APP_PASSWORD" }
tenant = "72F988BF-86F1-41AF-91AB-2D7CD011DB47"

[destinations.teams.interactions]
via = "http"

[destinations.teams-domain]
kind = "teams"
app_id = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
app_password = { secret = "HERALD_TEAMS_APP_PASSWORD" }
tenant = "contoso.onmicrosoft.com"

[destinations.teams-domain.interactions]
via = "http"

[destinations.teams-quiet]
kind = "teams"
app_id = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
app_password = { secret = "HERALD_TEAMS_APP_PASSWORD" }
tenant = "72f988bf-86f1-41af-91ab-2d7cd011db47"

[destinations.teams-hook]
kind = "teams"
webhook = { secret = "HERALD_TEAMS_WEBHOOK" }

[sources.herald]
kind = "github"
repository = "nightworksio/herald"
"#;

/// `people` people, each its own empty table.
fn named(people: usize) -> String {
    (0..people).fold(String::new(), |mut text, n| {
        let _ = writeln!(text, "[people.p{n}]");
        text
    })
}

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn text(store: &str, tables: &str) -> String {
    let key = if store == "markers" {
        String::new()
    } else {
        "key = { secret = \"HERALD_STORE_KEY\" }".to_owned()
    };
    let destinations = DESTINATIONS.replace("«key»", &"0123456789abcdef".repeat(4));
    format!("version = 1\n\n[store]\nkind = \"{store}\"\n{key}\n{destinations}\n{tables}")
}

fn route(destination: &str, extra: &str) -> String {
    let channel = if ["discord", "serverless", "unheard", "discord-hook"].contains(&destination) {
        "523456789012345678"
    } else {
        "C0123456789"
    };
    let place = if destination.starts_with("teams") {
        "conversation = \"19:abc@thread.tacv2\"".to_owned()
    } else if destination == "matrix" {
        "room = \"!room:matrix.example\"".to_owned()
    } else {
        format!("channel = \"{channel}\"")
    };
    format!(
        "[[routes]]\nid = \"pulls\"\nsources = [\"herald\"]\ndestination = \"{destination}\"\ntemplate = \"herald:pull-request\"\n{place}\n{extra}\n"
    )
}

fn loaded(tables: &str) -> Config {
    load(
        "herald.toml",
        &text("sqlite", tables),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap()
}

fn errors(store: &str, tables: &str) -> String {
    load(
        "herald.toml",
        &text(store, tables),
        &nothing,
        &crate::common::kinds(),
    )
    .unwrap_err()
    .to_string()
}

#[test]
fn a_route_offers_the_buttons_it_names_for_a_week_or_as_long_as_it_says() {
    let config = loaded(&route("slack", "act = [\"review\"]"));
    let act = config.routes[0].route.delivery.act.clone().unwrap();
    assert_eq!(
        (act.acts, act.lasts, act.confirm, act.snooze),
        (vec![Act::Review], OFFER_LASTS, Confirm::SignIn, Vec::new())
    );
    let config = loaded(&route("slack", "act = [\"review\"]\noffer_lasts = \"30d\""));
    let act = config.routes[0].route.delivery.act.clone().unwrap();
    assert_eq!(act.lasts, SignedDuration::from_hours(720));
    assert!(!act.says_login);
    let says = |written: &str| {
        acting(&route(
            "slack",
            &format!("act = [\"review\"]\nact_says_login = {written}"),
        ))
        .says_login
    };
    assert!(says("true"));
    assert!(!says("false"));
    assert_eq!(
        loaded(&route("slack", "")).routes[0].route.delivery.act,
        None
    );
    assert_eq!(
        loaded(&route("slack", "act = []")).routes[0]
            .route
            .delivery
            .act,
        None
    );
}

#[test]
fn a_route_s_buttons_are_refused_where_it_cannot_offer_them() {
    for (written, key) in [
        ("offer_lasts = \"1d\"", "routes[0].offer_lasts"),
        ("act_says_login = true", "routes[0].act_says_login"),
        ("act_line = \"none\"", "routes[0].act_line"),
    ] {
        let said = errors("sqlite", &route("slack", written));
        assert!(
            said.contains(key)
                && said.contains("the route offers no button that acts; drop it, or give act"),
            "{said}"
        );
    }
    let said = errors(
        "sqlite",
        &route("slack", "act = [\"review\"]\noffer_lasts = \"31d\""),
    );
    assert!(
        said.contains("routes[0].offer_lasts") && said.contains("an offer lasts at most 30d"),
        "{said}"
    );
    let said = errors("sqlite", &route("slack", "act = [\"review\", \"review\"]"));
    assert!(said.contains("each button is named once"), "{said}");
    let said = errors("sqlite", &route("unteamed", "act = [\"review\"]"));
    assert!(
        said.contains("routes[0].act")
            && said
                .contains("a press is taken only from the destination's own workspace; give team"),
        "{said}"
    );
    let said = errors("sqlite", &route("hooked", "act = [\"review\"]"));
    assert!(
        said.contains(
            "a button that acts is posted by a bot, and its press names the post; give token"
        ),
        "{said}"
    );
    for (destination, why) in [
        (
            "silent",
            "a button that acts is pressed through the destination's interactions",
        ),
        (
            "serverless",
            "a press is taken only from the destination's own server; give interactions.guild",
        ),
        (
            "unheard",
            "a button that acts is pressed through the destination's interactions",
        ),
        (
            "discord-hook",
            "a button that acts is posted by a bot, and its press names the post; give token",
        ),
        (
            "matrix",
            "a command that acts is given through the destination's interactions",
        ),
        (
            "teams-domain",
            "a press is taken only from the destination's own tenant; give tenant, its id",
        ),
        (
            "teams-quiet",
            "a button that acts is pressed through the destination's interactions",
        ),
        (
            "teams-hook",
            "a button that acts is posted by a bot, and its press names the post; give app_id and app_password",
        ),
    ] {
        let said = errors("sqlite", &route(destination, "act = [\"review\"]"));
        assert!(said.contains(why), "{destination}: {said}");
    }
    assert_eq!(
        loaded(&route("teams", "act = [\"review\"]")).routes[0]
            .route
            .delivery
            .act
            .as_ref()
            .map(|act| act.acts.clone()),
        Some(vec![Act::Review])
    );
    assert_eq!(
        loaded(&route("discord", "act = [\"review\"]")).routes[0]
            .route
            .delivery
            .act
            .as_ref()
            .map(|act| act.acts.clone()),
        Some(vec![Act::Review])
    );
    let said = errors("markers", &route("slack", "act = [\"review\"]"));
    assert!(
        said.contains(
            "the markers store keeps no records, so it keeps no offer a press could name"
        ),
        "{said}"
    );
    let said = errors("sqlite", &route("slack", "act = [\"merge\"]"));
    assert!(said.contains("routes[0]"), "{said}");
}

#[test]
fn each_person_is_named_by_their_id_on_each_destination_and_login_on_each_forge() {
    let config = loaded(
        "[people.ada]\nchat = { slack = \"U0123456789\", discord = \"423456789012345678\" }\nforge = { \"github.com\" = \"ada\", \"git.example:8443\" = \"ada-l\" }\n\n[people.bob]\nchat = { slack = \"U0123456780\" }\n",
    );
    let slack = DestinationName::new("slack");
    let (name, ada) = config.people.on(&slack, "U0123456789").unwrap();
    assert_eq!(name, "ada");
    assert_eq!(ada.forge["github.com"], "ada");
    assert_eq!(ada.forge["git.example:8443"], "ada-l");
    assert_eq!(
        config
            .people
            .on(&DestinationName::new("discord"), "423456789012345678")
            .map(|(name, _)| name),
        Some("ada")
    );
    assert_eq!(
        config
            .people
            .on(&slack, "U0123456780")
            .map(|(name, _)| name),
        Some("bob")
    );
    assert_eq!(config.people.on(&slack, "U9"), None);
    assert_eq!(
        config
            .people
            .on(&DestinationName::new("discord"), "U0123456789"),
        None
    );
    assert!(loaded("").people.0.is_empty());
}

#[test]
fn a_person_written_as_they_cannot_be_is_refused_by_key() {
    for (tables, key, said) in [
        (
            "[people.ada]\nchat = { nowhere = \"U1\" }\n",
            "people.ada.chat.nowhere",
            "no destination of that name is configured",
        ),
        (
            "[people.ada]\nchat = { unteamed = \"U1\" }\n",
            "people.ada.chat.unteamed",
            "give team",
        ),
        (
            "[people.ada]\nchat = { slack = \"U 1\" }\n",
            "people.ada.chat.slack",
            "an id is printable ASCII with no space",
        ),
        (
            "[people.ada]\nchat = { slack = \"U1\" }\n[people.bob]\nchat = { slack = \"U1\" }\n",
            "people.bob.chat.slack",
            "another person is named by this id on this destination",
        ),
        (
            "[people.ada]\nforge = { \"https://github.com\" = \"ada\" }\n",
            "people.ada.forge.https://github.com",
            "it is not a forge's host",
        ),
        (
            "[people.ada]\nforge = { \"GitHub.com\" = \"ada\" }\n",
            "people.ada.forge.GitHub.com",
            "it is not a forge's host",
        ),
        (
            "[people.ada]\nforge = { \"github.com\" = \"\" }\n",
            "people.ada.forge.github.com",
            "a login is printable ASCII with no space",
        ),
        (
            "[people.ada]\nemail = \"ada@example.org\"\n",
            "people.ada",
            "email",
        ),
    ] {
        let errors = errors("sqlite", tables);
        assert!(
            errors.contains(key) && errors.contains(said),
            "{tables}: {errors}"
        );
    }
    let long = format!(
        "[people.ada]\nchat = {{ slack = \"{}\" }}\n",
        "U".repeat(256)
    );
    assert!(errors("sqlite", &long).contains("at most 255 bytes"));
    let longest = format!(
        "[people.ada]\nchat = {{ slack = \"{}\" }}\n",
        "U".repeat(255)
    );
    assert_eq!(loaded(&longest).people.0.len(), 1);
    assert!(
        errors("sqlite", &named(MOST_PEOPLE + 1))
            .contains(&format!("a config names at most {MOST_PEOPLE} people"))
    );
    assert_eq!(loaded(&named(MOST_PEOPLE)).people.0.len(), MOST_PEOPLE);
}

fn acting(tables: &str) -> herald_core::Acting {
    loaded(tables).routes[0].route.delivery.act.clone().unwrap()
}

#[test]
fn a_route_that_signs_in_confirms_as_it_says_and_snoozes_a_day_or_a_week_where_unset() {
    let act = acting(&route(
        "discord",
        "act = [\"snooze\", \"rerun\", \"review\"]",
    ));
    assert_eq!(act.acts, [Act::Rerun, Act::Snooze, Act::Review]);
    assert_eq!(act.confirm, Confirm::SignIn);
    assert_eq!(act.snooze, SNOOZE);
    assert!(act.signs_in());
    for (written, confirm) in [
        ("sign-in", Confirm::SignIn),
        ("answer", Confirm::Answer),
        ("none", Confirm::None),
    ] {
        let extra = format!("act = [\"rerun\"]\nconfirm = \"{written}\"");
        let act = acting(&route("discord", &extra));
        assert_eq!((act.confirm, act.snooze), (confirm, Vec::new()));
    }
    let act = acting(&route(
        "slack",
        "act = [\"snooze\"]\nsnooze = [\"1h\", \"3d\", \"30d\"]",
    ));
    assert_eq!(
        act.snooze,
        [
            SignedDuration::from_hours(1),
            SignedDuration::from_hours(72),
            SignedDuration::from_hours(720)
        ]
    );
    assert!(!acting(&route("slack", "act = [\"review\"]")).signs_in());
}

#[test]
fn a_confirm_or_a_snooze_the_route_cannot_use_is_named() {
    for (destination, extra, key, why) in [
        (
            "slack",
            "act = [\"rerun\"]\nconfirm = \"answer\"",
            "routes[0].confirm",
            "a slack destination opens its own confirm dialog; drop confirm",
        ),
        (
            "discord",
            "act = [\"review\"]\nconfirm = \"none\"",
            "routes[0].confirm",
            "the route offers no button that is confirmed; drop it, or give act a button but review",
        ),
        (
            "discord",
            "confirm = \"none\"",
            "routes[0].confirm",
            "the route offers no button that acts; drop it, or give act",
        ),
        (
            "discord",
            "snooze = [\"1d\"]",
            "routes[0].snooze",
            "the route offers no button that acts; drop it, or give act",
        ),
        (
            "discord",
            "act = [\"rerun\"]\nsnooze = [\"1d\"]",
            "routes[0].snooze",
            "the route offers no snooze; drop it, or give act \"snooze\"",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = []",
            "routes[0].snooze",
            "a snooze offers 1 to 3 lengths",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = [\"1d\", \"2d\", \"3d\", \"4d\"]",
            "routes[0].snooze",
            "a snooze offers 1 to 3 lengths",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = [\"1d\", \"24h\"]",
            "routes[0].snooze",
            "each length is named once",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = [\"90m\"]",
            "routes[0].snooze",
            "a snooze lasts whole hours from 1h to 30d",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = [\"30m\"]",
            "routes[0].snooze",
            "a snooze lasts whole hours from 1h to 30d",
        ),
        (
            "discord",
            "act = [\"snooze\"]\nsnooze = [\"31d\"]",
            "routes[0].snooze",
            "a snooze lasts whole hours from 1h to 30d",
        ),
    ] {
        let said = errors("sqlite", &route(destination, extra));
        assert!(said.contains(key) && said.contains(why), "{extra}: {said}");
    }
}

#[test]
fn a_teams_bot_offers_buttons_that_sign_in_each_confirmed_as_its_route_says() {
    let teams = loaded(&route(
        "teams",
        "act = [\"rerun\", \"snooze\"]\nconfirm = \"answer\"",
    ));
    let acting = teams.routes[0].route.delivery.act.as_ref().unwrap();
    assert_eq!(
        (acting.acts.clone(), acting.confirm),
        (vec![Act::Rerun, Act::Snooze], herald_core::Confirm::Answer)
    );
}

#[test]
fn a_route_tells_a_press_s_step_where_its_act_line_says_and_its_destination_can() {
    let line = |destination: &str, extra: &str| {
        acting(&route(destination, &format!("act = [\"review\"]\n{extra}"))).line
    };
    for (destination, extra, told) in [
        ("slack", "", ActLine::Thread),
        ("slack", "act_line = \"channel\"", ActLine::Channel),
        ("slack", "act_line = \"none\"", ActLine::None),
        ("discord", "", ActLine::Thread),
        ("discord", "act_line = \"reply\"", ActLine::Reply),
        ("teams", "", ActLine::Channel),
        ("teams", "threads = true", ActLine::Thread),
        ("teams", "act_line = \"thread\"", ActLine::Thread),
        (
            "teams",
            "threads = true\nact_line = \"channel\"",
            ActLine::Channel,
        ),
    ] {
        assert_eq!(line(destination, extra), told, "{destination}: {extra}");
    }
    for (destination, written, takes) in [
        (
            "slack",
            "reply",
            "a slack route takes \"thread\", \"channel\" or \"none\"",
        ),
        (
            "discord",
            "channel",
            "a discord route takes \"thread\", \"reply\" or \"none\"",
        ),
        (
            "teams",
            "reply",
            "a teams route takes \"channel\", \"thread\" or \"none\"",
        ),
    ] {
        let said = errors(
            "sqlite",
            &route(
                destination,
                &format!("act = [\"review\"]\nact_line = \"{written}\""),
            ),
        );
        assert!(
            said.contains("routes[0].act_line") && said.contains(takes),
            "{said}"
        );
    }
}

#[test]
fn a_press_reads_the_host_s_secrets_where_a_button_signs_in_or_a_source_approves_as_the_person() {
    let review = route("slack", "act = [\"review\"]");
    let lab = |approve: &str| {
        format!("[sources.lab]\nkind = \"gitlab\"\nrepository = \"g/open\"\n{approve}\n")
    };
    assert!(!loaded(&review).presses());
    assert!(!loaded(&format!("{review}{}", lab(""))).presses());
    assert!(loaded(&route("slack", "act = [\"rerun\"]")).presses());
    assert!(
        loaded(&format!(
            "{review}{}",
            lab("approve = \"as-person\"\napprove_sign_in = { client_id = \"gitlab-approves\" }")
        ))
        .presses()
    );
    assert!(
        loaded(&format!(
            "{review}{}",
            lab("approve = \"as-person\"\napprove_token = { key = { secret = \"HERALD_APPROVE_KEY\" } }")
        ))
        .presses()
    );
}
