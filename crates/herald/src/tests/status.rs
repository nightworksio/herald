//! `herald status`: what each run did, read back from the activity record
//! the store keeps (ADR-0099).

use super::world::*;
use crate::*;

fn announced(setup: &Setup, world: &World, status: u16) -> u8 {
    world.state.lock().unwrap().discord.push((
        "/channels/1566200000000000100/messages".to_owned(),
        status,
        r#"{"id":"1"}"#.to_owned(),
    ));
    herald(setup, world, &ANNOUNCE).code
}

/// Each line of `out` with the time it starts with taken off.
fn untimed(out: &str) -> Vec<String> {
    out.lines()
        .map(|line| {
            line.split_once(' ')
                .filter(|(at, _)| at.parse::<jiff::Timestamp>().is_ok())
                .map_or(line, |(_, rest)| rest)
                .to_owned()
        })
        .collect()
}

const SENT: &str =
    "announce cli release github.com/212613049/v2.103.3 of cli: releases sent (1 landed)";

#[test]
fn what_an_announcement_did_is_shown_and_withheld_unless_said_private() {
    let setup = setup(CONFIG);
    let world = World::default();
    assert_eq!(announced(&setup, &world, 200), DONE);
    let shown = herald(&setup, &world, &["status"]);
    assert_eq!(
        (shown.code, shown.out.as_str(), shown.err.as_str()),
        (
            DONE,
            "1 private entries were withheld; --private, or [cli] private, prints them.\n",
            ""
        )
    );
    let private = herald(&setup, &world, &["status", "--private"]);
    assert_eq!(
        (private.code, untimed(&private.out)),
        (DONE, vec![SENT.to_owned()])
    );
    let json = herald(&setup, &world, &["status", "--private", "--format", "json"]);
    let listed: serde_json::Value = serde_json::from_str(&json.out).unwrap();
    assert_eq!(listed["withheld"], 0);
    assert_eq!(listed["uncounted"], 0);
    assert_eq!(listed["entries"][0]["run"], "announce");
    assert_eq!(
        listed["entries"][0]["did"]["routes"][0]["outcome"]["outcome"],
        "sent"
    );
    let since = herald(
        &setup,
        &world,
        &["status", "--private", "--since", "2999-01-01"],
    );
    assert_eq!((since.code, since.out.as_str()), (DONE, ""));
}

#[test]
fn the_requests_refused_are_shown_after_the_entries() {
    use herald_ports::{Activity as _, Store as _};
    let setup = setup(CONFIG);
    let world = World::default();
    announced(&setup, &world, 200);
    let store = kept(&world);
    let activity = store.activity().unwrap();
    let mut day = pollster::block_on(activity.activity_days())
        .unwrap()
        .remove(0);
    let at = day.entries[0].at;
    day.refusing(("sources.github", herald_core::Unadmitted::Replay), 2, at);
    let current = pollster::block_on(activity.activity_day(&day.day))
        .unwrap()
        .map(|kept| kept.version);
    pollster::block_on(activity.put_activity_day(&day, current)).unwrap();
    let shown = herald(&setup, &world, &["status", "--private"]);
    assert_eq!(
        (shown.code, untimed(&shown.out)),
        (
            DONE,
            vec![
                SENT.to_owned(),
                format!("2 requests to sources.github refused: replay, the last at {at}")
            ]
        )
    );
}

#[test]
fn a_record_that_cannot_be_read_ends_status_with_1_and_says_why() {
    let setup = setup(CONFIG);
    let world = World::default();
    announced(&setup, &world, 200);
    world.state.lock().unwrap().failing = Some(lunarlight_http::Method::Get);
    let unread = herald(&setup, &world, &["status"]);
    assert_eq!((unread.code, unread.out.as_str()), (STOPPED, ""));
    assert!(
        unread.err.starts_with("the store could not be reached: "),
        "{}",
        unread.err
    );
}

#[test]
fn a_route_that_stopped_in_the_window_ends_status_with_1() {
    let setup = setup(CONFIG);
    let world = World::default();
    assert_eq!(announced(&setup, &world, 403), STOPPED);
    let stopped =
        "announce cli release github.com/212613049/v2.103.3 of cli: releases stopped: refused";
    let shown = herald(&setup, &world, &["status", "--private"]);
    assert_eq!(
        (shown.code, untimed(&shown.out)),
        (STOPPED, vec![stopped.to_owned()])
    );
    let asked = [
        "status",
        "--private",
        "--route",
        "releases",
        "--outcome",
        "stopped",
    ];
    let narrowed = herald(&setup, &world, &asked);
    assert_eq!(
        (narrowed.code, untimed(&narrowed.out)),
        (STOPPED, vec![stopped.to_owned()])
    );
    let sent = herald(
        &setup,
        &world,
        &["status", "--private", "--outcome", "sent"],
    );
    assert_eq!((sent.code, sent.out.as_str()), (DONE, ""));
    let elsewhere = herald(
        &setup,
        &world,
        &["status", "--private", "--source", "other"],
    );
    assert_eq!((elsewhere.code, elsewhere.out.as_str()), (DONE, ""));
}

#[test]
fn a_summary_names_no_private_entry_and_counts_them() {
    let mut setup = setup(CONFIG);
    let world = World::default();
    announced(&setup, &world, 200);
    let unset = herald(&setup, &world, &["status", "--summary"]);
    assert_eq!(
        (unset.code, unset.err.as_str()),
        (
            STOPPED,
            "--summary writes to $GITHUB_STEP_SUMMARY, which is not set\n"
        )
    );
    let path = setup.directory.path().join("summary.md");
    std::fs::write(&path, "# Before\n").unwrap();
    setup
        .vars
        .insert("GITHUB_STEP_SUMMARY".to_owned(), path.display().to_string());
    let shown = herald(&setup, &world, &["status", "--private", "--summary"]);
    assert_eq!(untimed(&shown.out), [SENT]);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "# Before\n## herald status\n\nNothing public happened in the window.\n\n1 private entries are not shown here.\n"
    );
    setup.vars.insert(
        "GITHUB_STEP_SUMMARY".to_owned(),
        setup
            .directory
            .path()
            .join("absent")
            .join("summary.md")
            .display()
            .to_string(),
    );
    let unwritten = herald(&setup, &world, &["status", "--summary"]);
    assert_eq!(unwritten.code, STOPPED);
    assert!(
        unwritten
            .err
            .starts_with("the job's summary could not be written: "),
        "{}",
        unwritten.err
    );
}

#[test]
fn status_reads_nothing_where_the_record_is_off_the_store_keeps_none_or_the_outcome_is_none() {
    let world = World::default();
    let off = setup(&CONFIG.replace("[store]\n", "[store]\nactivity = false\n"));
    let refused = herald(&off, &world, &["status"]);
    assert_eq!(
        (refused.code, refused.err.as_str()),
        (
            STOPPED,
            "herald keeps no activity record: [store] activity is false; set it to true, or remove it, to keep one\n"
        )
    );
    let markers = setup(&CONFIG.replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n",
        "kind = \"markers\"\n",
    ));
    let unkept = herald(&markers, &world, &["status"]);
    assert_eq!(
        (unkept.code, unkept.err.as_str()),
        (
            STOPPED,
            "the markers store keeps no activity record; choose a store that keeps records\n"
        )
    );
    let unnamed = herald(&setup(CONFIG), &world, &["status", "--outcome", "lost"]);
    assert_eq!(unnamed.code, STOPPED);
    assert!(
        unnamed
            .err
            .starts_with("--outcome names no outcome; give one of sent, already,"),
        "{}",
        unnamed.err
    );
}

#[test]
fn a_run_s_output_says_once_where_an_activity_entry_was_not_kept() {
    let log = herald_compose::Log::unconfigured(|_| None, herald_environment::SystemClock);
    let warned = "herald could not keep what this run did in its activity record, so herald status does not show it: full";
    let mut written = Vec::new();
    let out = &mut output::Logged::new(&mut written, &log);
    log.missed().missed("full".to_owned());
    out.info("polled");
    out.info("polled");
    log.missed().missed("full".to_owned());
    out.ended();
    out.ended();
    assert_eq!(
        String::from_utf8(written).unwrap(),
        format!("{warned}\npolled\npolled\n{warned}\n")
    );
}

/// [`CONFIG`] serving the status page by link at `https://herald.example`.
fn linking() -> String {
    format!("{CONFIG}[server]\nurl = \"https://herald.example\"\n[status]\nserve = true\n")
}

/// The link the first line of `out` prints, where it prints one.
fn printed_link(out: &str) -> herald_pages::Link {
    let printed = out.lines().next().unwrap();
    let query = printed
        .strip_prefix("https://herald.example/status?")
        .unwrap();
    herald_pages::Link::parse(query).unwrap()
}

/// Whether `link` opens the page under the key the store keeps.
fn opens(world: &World, link: &herald_pages::Link) -> bool {
    use herald_ports::{LinkKeys as _, Store as _};
    let store = kept(world);
    let key = pollster::block_on(store.link_keys().unwrap().link_key())
        .unwrap()
        .unwrap()
        .value;
    pollster::block_on(herald_flows::opens(
        &herald_crypto::RingVerifier::verifying(),
        &key,
        link,
        jiff::Timestamp::now(),
    ))
}

#[test]
fn a_link_is_signed_under_the_key_made_once_and_a_new_key_ends_every_older_link() {
    let setup = setup(&linking());
    let world = World::default();
    let first = herald(&setup, &world, &["status", "--link"]);
    assert_eq!((first.code, first.err.as_str()), (DONE, ""));
    let lines: Vec<&str> = first.out.lines().collect();
    assert_eq!(lines.len(), 2, "{}", first.out);
    let link = printed_link(&first.out);
    assert_eq!(
        lines[1],
        format!(
            "It opens the status page until {}, to whoever holds it; herald status --new-key ends it sooner.",
            link.until
        )
    );
    assert!(opens(&world, &link));
    let again = printed_link(&herald(&setup, &world, &["status", "--link"]).out);
    assert!(opens(&world, &again));
    let replaced = herald(&setup, &world, &["status", "--new-key"]);
    assert_eq!(
        (replaced.code, replaced.out.as_str()),
        (
            DONE,
            "The status page's link key is replaced: no link signed under the key it replaces opens the page.\n"
        )
    );
    assert!(!opens(&world, &link) && !opens(&world, &again));
    let both = herald(&setup, &world, &["status", "--new-key", "--link"]);
    assert_eq!(both.code, DONE);
    let after = both.out.lines().nth(1).unwrap();
    let fresh = herald_pages::Link::parse(
        after
            .strip_prefix("https://herald.example/status?")
            .unwrap(),
    )
    .unwrap();
    assert!(opens(&world, &fresh));
}

#[test]
fn a_link_is_refused_where_the_page_is_not_served_by_link_has_no_address_or_no_store_keeps_its_key()
{
    let world = World::default();
    let refused = |config: &str, args: &[&str]| {
        let run = herald(&setup(config), &world, args);
        (run.code, run.err)
    };
    let unlinked = "the status page is not served by link; set [status] serve = true, and access = \"link\" or leave access out\n";
    assert_eq!(
        refused(CONFIG, &["status", "--link"]),
        (STOPPED, unlinked.to_owned())
    );
    let unaddressed = format!("{CONFIG}[status]\nserve = true\n");
    assert_eq!(
        refused(&unaddressed, &["status", "--link"]),
        (
            STOPPED,
            "a link to the status page starts with [server] url; set it to herald's public address\n"
                .to_owned()
        )
    );
    let markers = linking().replace(
        "kind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n",
        "kind = \"markers\"\n",
    );
    assert_eq!(
        refused(&markers, &["status", "--new-key"]),
        (
            STOPPED,
            "the markers store keeps no records, so it holds no key for the status page's links; choose a store that keeps records\n"
                .to_owned()
        )
    );
    let (code, said) = refused(&linking(), &["status", "--link", "--since", "7d"]);
    assert_ne!(code, DONE);
    assert!(said.contains("cannot be used with"), "{said}");
}

/// [`linking`] naming the marker key and a token for its source, beside its
/// store's secrets, with only its store's set.
fn store_secrets_alone() -> Setup {
    let mut setup = setup(&format!(
        "{}[markers]\nkey = {{ secret = \"HERALD_MARKER_SECRET\" }}\n",
        linking().replace(
            "repository = \"cli/cli\"\n",
            "repository = \"cli/cli\"\ntoken = { secret = \"HERALD_READ\" }\n"
        )
    ));
    setup.vars.remove("HERALD_DISCORD_TOKEN");
    setup
}

#[test]
fn a_command_that_reads_what_herald_keeps_needs_its_store_s_secrets_alone() {
    let setup = store_secrets_alone();
    let world = World::default();
    let linked = herald(&setup, &world, &["status", "--link"]);
    assert_eq!((linked.code, linked.err.as_str()), (DONE, ""));
    assert!(opens(&world, &printed_link(&linked.out)));
    let replaced = herald(&setup, &world, &["status", "--new-key", "--link"]);
    assert_eq!((replaced.code, replaced.err.as_str()), (DONE, ""));
    for args in [&["status"][..], &["status", "--format", "json"]] {
        let shown = herald(&setup, &world, args);
        assert_eq!((shown.code, shown.err.as_str()), (DONE, ""), "{args:?}");
    }
}

#[test]
fn a_command_that_sends_names_every_secret_it_misses_and_sends_nothing() {
    let setup = store_secrets_alone();
    let world = World::default();
    let unset = |key: &str, name: &str| {
        format!("{key}: no secret is named {name}; set it where this platform keeps secrets")
    };
    let destination = unset("destinations.discord.token", "HERALD_DISCORD_TOKEN");
    let marker = unset("markers.key", "HERALD_MARKER_SECRET");
    let announced = herald(&setup, &world, &ANNOUNCE);
    assert_eq!(
        (announced.code, announced.out.as_str(), announced.err),
        (STOPPED, "", format!("{destination}\n{marker}\n"))
    );
    let logged = herald(
        &setup,
        &world,
        &["announce", "--from", "github", "--log-format", "json"],
    );
    let records: Vec<serde_json::Value> = logged
        .err
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        records
            .iter()
            .map(|record| (record["level"].as_str(), record["message"].as_str()))
            .collect::<Vec<_>>(),
        [
            (Some("error"), Some(destination.as_str())),
            (Some("error"), Some(marker.as_str())),
        ],
        "{}",
        logged.err
    );
    let polled = herald(&setup, &world, &["poll"]);
    assert_eq!(
        (polled.code, polled.out.as_str(), polled.err),
        (
            STOPPED,
            "",
            format!(
                "{destination}\n{marker}\n{}\n",
                unset("sources.cli.token", "HERALD_READ")
            )
        )
    );
    assert_eq!(world.state.lock().unwrap().seen, Vec::<String>::new());
}
