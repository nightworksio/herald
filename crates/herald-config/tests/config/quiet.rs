//! Quiet hours on a destination or a route, read with their defaults, and
//! every mistake in them named by key (ADR-0096).

use herald_config::load;
use herald_core::{
    GroupUntil, Kind, Match, QUIET_MOST, Quiet, QuietDeliver, QuietEdits, RouteId, Urgent, WEEKEND,
};
use jiff::SignedDuration;
use jiff::civil::{Time, Weekday};
use jiff::tz::TimeZone;

const HEAD: &str = r#"version = 1

[store]
kind = "sqlite"

[destinations.team]
kind = "slack"
webhook = { secret = "HERALD_SLACK_WEBHOOK" }

[destinations.fedi]
kind = "activitypub"
domain = "herald.example"
key = { secret = "HERALD_ACTIVITYPUB_KEY" }

[sources.org]
kind = "github"
owner = "lemonfiber"

[templates.t]
title = "{{ event.title }}"
body = "{% for member in events %}{{ member.project }}{% endfor %}"
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn loaded(text: &str) -> Result<herald_config::Config, String> {
    load("herald.toml", text, &nothing, &crate::common::kinds()).map_err(|error| error.to_string())
}

fn with(destination: &str, route: &str) -> Result<herald_config::Config, String> {
    let head = HEAD.replace(
        "webhook = { secret = \"HERALD_SLACK_WEBHOOK\" }\n",
        &format!("webhook = {{ secret = \"HERALD_SLACK_WEBHOOK\" }}\n{destination}\n"),
    );
    loaded(&format!(
        "{head}\n[[routes]]\nid = \"night\"\nsources = [\"org\"]\ndestination = \"team\"\ntemplate = \"t\"\n{route}\n"
    ))
}

fn kept(config: &herald_config::Config) -> Option<&Quiet> {
    config
        .routes
        .iter()
        .find(|route| route.route.id == RouteId::new("night"))
        .and_then(|route| route.route.delivery.quiet.as_ref())
}

fn time(hour: i8, minute: i8) -> Time {
    Time::constant(hour, minute, 0, 0)
}

#[test]
fn a_destination_s_quiet_hours_reach_every_route_to_it_with_their_defaults() {
    let config = with("quiet = { between = [\"19:00\", \"08:00\"] }", "").unwrap();
    let quiet = kept(&config).unwrap();
    assert_eq!(quiet.windows.len(), 1);
    let window = &quiet.windows[0];
    assert_eq!((window.from, window.to), (time(19, 0), time(8, 0)));
    assert_eq!(window.days, Vec::<Weekday>::new());
    assert!(!window.weekends);
    assert_eq!(window.zone, TimeZone::UTC);
    assert_eq!(quiet.deliver, QuietDeliver::One);
    assert_eq!(quiet.urgent, vec![Urgent::Kind(Kind::ALERT)]);
    assert_eq!(quiet.most, QUIET_MOST);
    assert_eq!(quiet.edits, QuietEdits::Send);
    assert!(with("", "").map(|config| kept(&config).is_none()).unwrap());
}

#[test]
fn a_route_s_quiet_hours_win_and_false_keeps_none() {
    let destination = "quiet = { between = [\"19:00\", \"08:00\"] }";
    let own = with(
        destination,
        "quiet = { between = [\"12:00\", \"13:00\"], days = [\"mon\", \"fri\"], weekends = true, deliver = \"each\", urgent = [\"alert\", \"run\"], most = 100, edits = \"hold\" }",
    )
    .unwrap();
    let quiet = kept(&own).unwrap();
    let window = &quiet.windows[0];
    assert_eq!((window.from, window.to), (time(12, 0), time(13, 0)));
    assert_eq!(window.days, vec![Weekday::Monday, Weekday::Friday]);
    assert!(window.weekends);
    assert_eq!(quiet.deliver, QuietDeliver::Each);
    assert_eq!(
        quiet.urgent,
        vec![Urgent::Kind(Kind::ALERT), Urgent::Kind(Kind::RUN)]
    );
    assert_eq!(quiet.most, 100);
    assert_eq!(quiet.edits, QuietEdits::Hold);
    let off = with(destination, "quiet = false").unwrap();
    assert_eq!(kept(&off), None);
    let error = with(destination, "quiet = true").unwrap_err();
    assert!(
        error.contains("routes[0].quiet: quiet = true names no window"),
        "{error}"
    );
    assert_eq!(WEEKEND, [Weekday::Saturday, Weekday::Sunday]);
}

#[test]
fn several_windows_each_read_their_zone_and_share_what_they_give() {
    let config = with(
        "",
        "quiet = [{ between = [\"19:00\", \"23:00\"], zone = \"Europe/Amsterdam\", most = 10 }, { between = [\"06:00\", \"07:00\"], most = 10 }]",
    )
    .unwrap();
    let quiet = kept(&config).unwrap();
    assert_eq!(quiet.windows.len(), 2);
    assert_eq!(quiet.windows[0].zone.iana_name(), Some("Europe/Amsterdam"));
    assert_eq!(quiet.windows[1].zone, TimeZone::UTC);
    assert_eq!(quiet.most, 10);
}

#[test]
fn windows_that_give_a_setting_differently_do_not_load() {
    for (key, first, second) in [
        ("deliver", "\"one\"", "\"each\""),
        ("most", "10", "11"),
        ("edits", "\"send\"", "\"hold\""),
        ("urgent", "[\"alert\"]", "[]"),
    ] {
        let error = with(
            "",
            &format!(
                "quiet = [{{ between = [\"19:00\", \"23:00\"], {key} = {first} }}, {{ between = [\"06:00\", \"07:00\"], {key} = {second} }}]"
            ),
        )
        .unwrap_err();
        assert!(
            error.contains(&format!(
                "routes[0].quiet[1].{key}: the windows of one route's quiet hours give it the same"
            )),
            "{error}"
        );
    }
}

#[test]
fn each_mistake_in_a_window_is_named_by_its_key() {
    for (quiet, said) in [
        (
            "{ between = [\"08:00\", \"08:00\"] }",
            "routes[0].quiet.between: a quiet window's ends differ",
        ),
        (
            "{ between = [\"8:00\", \"09:00\"] }",
            "routes[0].quiet.between: a quiet window is two wall-clock times written \"HH:MM\"",
        ),
        (
            "{ between = [\"08:00\"] }",
            "routes[0].quiet.between: a quiet window is two wall-clock times",
        ),
        (
            "{ between = [\"19:00\", \"08:00\"], zone = \"Nowhere/Atlantis\" }",
            "routes[0].quiet.zone: there is no time zone \"Nowhere/Atlantis\"",
        ),
        (
            "{ between = [\"19:00\", \"08:00\"], urgent = [\"alert\", \"gossip\"] }",
            "routes[0].quiet.urgent[1]: there is no kind \"gossip\"",
        ),
        (
            "{ between = [\"19:00\", \"08:00\"], most = 0 }",
            "routes[0].quiet.most: an announcement of quiet hours takes from 1 to 100 events",
        ),
        (
            "{ between = [\"19:00\", \"08:00\"], most = 101 }",
            "routes[0].quiet.most: an announcement of quiet hours takes from 1 to 100 events",
        ),
        (
            "[]",
            "routes[0].quiet: a list of quiet hours names one window at least",
        ),
    ] {
        let error = with("", &format!("quiet = {quiet}")).unwrap_err();
        assert!(error.contains(said), "{quiet}: {error}");
    }
    let error = with("quiet = { between = [\"19:00\", \"19:00\"] }", "").unwrap_err();
    assert!(
        error.contains("destinations.team.quiet.between: a quiet window's ends differ"),
        "{error}"
    );
}

#[test]
fn urgent_takes_a_match_written_as_a_route_s_match_is() {
    let config = with(
        "quiet = { between = [\"19:00\", \"08:00\"], urgent = [\"alert\", { attributes = { conclusion = [\"failure\"] }, not = { projects = [\"sandbox\"] } }] }",
        "",
    )
    .unwrap();
    let urgent = &kept(&config).unwrap().urgent;
    assert_eq!(urgent[0], Urgent::Kind(Kind::ALERT));
    let Urgent::Matching(matching) = &urgent[1] else {
        panic!("{urgent:?}");
    };
    assert_eq!(
        matching.attributes["conclusion"],
        vec!["failure".to_owned()]
    );
    assert!(matching.not.is_some());
    assert_ne!(**matching, Match::default());
    for (written, said) in [
        (
            "{}",
            "destinations.team.quiet.urgent[0]: a match in urgent narrows by nothing, so nothing would be held; name what is urgent, or give quiet = false",
        ),
        (
            "{ areas = [\"docs\"] }",
            "destinations.team.quiet.urgent[0]: urgent takes what an event carries, and a pull request's areas are read for a route's match alone; remove areas",
        ),
        (
            "{ projects = [\"herald\"], not = { areas = [\"docs\"] } }",
            "destinations.team.quiet.urgent[0]: urgent takes what an event carries",
        ),
        (
            "{ attributes = { mood = [\"grim\"] } }",
            "destinations.team.quiet.urgent[0].attributes.mood: no kind of this config carries an attribute \"mood\"; the kinds carry",
        ),
        (
            "{ projects = [\"[\"] }",
            "destinations.team.quiet.urgent[0].projects[0]:",
        ),
        (
            "{ colour = \"red\" }",
            "destinations.team.quiet.urgent[0].colour: unknown field `colour`",
        ),
        (
            "3",
            "destinations.team.quiet.urgent[0]: invalid type: integer `3`, expected a kind, or a table written as a route's match is",
        ),
    ] {
        let error = with(
            &format!("quiet = {{ between = [\"19:00\", \"08:00\"], urgent = [{written}] }}"),
            "",
        )
        .unwrap_err();
        assert!(error.contains(said), "{written}: {error}");
    }
}

#[test]
fn a_route_whose_kinds_are_all_urgent_keeps_no_quiet_hours() {
    let error = with(
        "",
        "kinds = [\"release\"]\nquiet = { between = [\"19:00\", \"08:00\"], urgent = [\"release\"] }",
    )
    .unwrap_err();
    assert!(
        error.contains("routes[0].quiet: every kind the route takes is urgent (\"release\")"),
        "{error}"
    );
    assert!(
        with(
            "",
            "kinds = [\"release\"]\nquiet = { between = [\"19:00\", \"08:00\"] }",
        )
        .is_ok()
    );
}

#[test]
fn a_route_announcing_each_project_as_an_actor_delivers_its_quiet_hours_each() {
    let route = |deliver: &str| {
        loaded(&format!(
            "{HEAD}\n[[routes]]\nid = \"night\"\nsources = [\"org\"]\ndestination = \"fedi\"\ntemplate = \"t\"\nactor = \"{{{{ event.project }}}}\"\nquiet = {{ between = [\"19:00\", \"08:00\"]{deliver} }}\n"
        ))
    };
    let error = route("").unwrap_err();
    assert!(
        error.contains("routes[0].quiet: the route announces each project as an actor of its own"),
        "{error}"
    );
    assert!(route(", deliver = \"each\"").is_ok());
}

#[test]
fn a_route_to_a_herald_feed_keeps_no_quiet_hours() {
    let text = "version = 1\n[store]\nkind = \"sqlite\"\n[federation]\ndomain = \"herald.example\"\nkeys = [{ secret = \"HERALD_KEY\" }]\n[destinations.releases]\nkind = \"herald\"\n[sources.gate]\nkind = \"github\"\nrepository = \"nightworksio/php-mutation-gate\"\n[[routes]]\nid = \"fed\"\nsources = [\"gate\"]\ndestination = \"releases\"\n";
    assert!(loaded(text).is_ok());
    let error = loaded(&format!(
        "{text}quiet = {{ between = [\"19:00\", \"08:00\"] }}\n"
    ))
    .unwrap_err();
    assert!(
        error.contains(
            "routes[0].quiet: a herald feed or push publishes each event as an envelope of its own"
        ),
        "{error}"
    );
}

#[test]
fn quiet_hours_do_not_load_on_a_store_that_keeps_no_records() {
    let text = HEAD.replace("kind = \"sqlite\"", "kind = \"markers\"");
    let error = loaded(&format!(
        "{text}\n[[routes]]\nid = \"night\"\nsources = [\"org\"]\ndestination = \"team\"\ntemplate = \"t\"\nquiet = {{ between = [\"19:00\", \"08:00\"] }}\n"
    ))
    .unwrap_err();
    assert!(
        error.contains("routes[0].quiet: the markers store keeps no records, so it holds nothing for quiet hours; choose a store that keeps records, "),
        "{error}"
    );
    assert!(error.contains("git-branch"), "{error}");
    assert!(!error.contains("or \"markers\""), "{error}");
}

#[test]
fn a_group_until_calm_reads_its_calm_and_bounds_it() {
    let group = |extra: &str| {
        with(
            "",
            &format!("group = {{ key = \"{{{{ event.project }}}}\"{extra} }}"),
        )
    };
    let calm = group(", until = \"calm\"").unwrap();
    let grouping = calm.routes[0].route.delivery.group.as_ref().unwrap();
    assert_eq!(grouping.until, GroupUntil::Calm);
    assert_eq!(grouping.calm, SignedDuration::from_mins(2));
    let five = group(", until = \"calm\", calm = \"5m\"").unwrap();
    assert_eq!(
        five.routes[0].route.delivery.group.as_ref().unwrap().calm,
        SignedDuration::from_mins(5)
    );
    let error = group(", until = \"calm\", calm = \"31m\"").unwrap_err();
    assert!(
        error.contains("routes[0].group.calm: a group is due once its window passes"),
        "{error}"
    );
    let error = group(", calm = \"5m\"").unwrap_err();
    assert!(
        error.contains("routes[0].group.calm: calm is read only where until = \"calm\""),
        "{error}"
    );
}

#[test]
fn the_guide_s_example_loads_as_it_says() {
    let guide = include_str!("../../../../.docs/quiet.md");
    let example = guide
        .split("```toml\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .unwrap();
    let config = loaded(&format!(
        "version = 1\n[store]\nkind = \"sqlite\"\n[sources.org]\nkind = \"github\"\nowner = \"lemonfiber\"\n{example}"
    ))
    .unwrap();
    let quiet = config.routes[0].route.delivery.quiet.as_ref().unwrap();
    let window = &quiet.windows[0];
    assert_eq!((window.from, window.to), (time(19, 0), time(8, 0)));
    assert_eq!(window.days.len(), 5);
    assert!(window.weekends);
    assert_eq!(window.zone.iana_name(), Some("Europe/Amsterdam"));
}

#[test]
fn quiet_hours_are_a_table_or_a_list_and_false_only_on_a_route() {
    let error = with("quiet = false", "").unwrap_err();
    assert!(
        error.contains("destinations.team.quiet: a destination's quiet hours are a table with between, or a list of them; say quiet = false on a route"),
        "{error}"
    );
    let error = with("", "quiet = \"night\"").unwrap_err();
    assert!(
        error.contains("expected a table of quiet hours, a list of them, or false"),
        "{error}"
    );
}
