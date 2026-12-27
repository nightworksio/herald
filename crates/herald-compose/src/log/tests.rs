use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use herald_config::{Level, LogFormat};
use herald_core::{FilterKey, RouteId, SourceName};
use herald_ports::Passed;
use herald_testing::FakeClock;
use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response};
use lunarlight_redact::Learned;
use lunarlight_secret::{Secret, SecretText};

use super::*;

fn configured(level: Level, format: LogFormat) -> herald_config::Log {
    herald_config::Log {
        level,
        format,
        ..herald_config::Log::default()
    }
}

/// The time every JSON line the tests write carries.
const NOW: &str = "2026-11-27T15:00:00Z";

fn clock() -> FakeClock {
    FakeClock::at(NOW.parse().unwrap())
}

fn scrubber() -> Learned {
    herald_ports::scrubber(herald_config::Log::SCRUB_FROM)
}

fn told() -> [Told; 4] {
    [
        Told::debug("read the config"),
        Told::info("polled"),
        Told::warn("a request was refused"),
        Told::error("stopped"),
    ]
}

#[test]
fn a_log_writes_each_line_at_least_as_grave_as_its_level() {
    let none = |_: &str| None;
    let lines = |level| {
        Log::of(
            &configured(level, LogFormat::Text),
            none,
            scrubber(),
            clock(),
        )
        .map(|log| log.lines(told()))
    };
    assert_eq!(
        lines(Level::Debug),
        Ok(vec![
            "read the config".to_owned(),
            "polled".to_owned(),
            "a request was refused".to_owned(),
            "stopped".to_owned()
        ])
    );
    assert_eq!(
        lines(Level::Info),
        Ok(vec![
            "polled".to_owned(),
            "a request was refused".to_owned(),
            "stopped".to_owned()
        ])
    );
    assert_eq!(
        lines(Level::Warn),
        Ok(vec![
            "a request was refused".to_owned(),
            "stopped".to_owned()
        ])
    );
    assert_eq!(lines(Level::Error), Ok(vec!["stopped".to_owned()]));
}

#[test]
fn a_json_log_writes_an_object_a_line_with_its_level_and_its_scrubbed_message() {
    let scrubber = scrubber();
    let token = format!("ghs_{}", "q7Rt".repeat(9));
    scrubber.keep(&Secret::named("github_apps.release", token.as_str()));
    let log = Log::of(
        &configured(Level::Info, LogFormat::Json),
        |_| None,
        scrubber,
        clock(),
    );
    let written = log.map(|log| {
        log.lines([
            Told::error(format!("the forge said \"{token}\" is unknown")),
            Told::info("done"),
        ])
    });
    assert_eq!(
        written,
        Ok(vec![
            r#"{"time":"2026-11-27T15:00:00Z","level":"error","message":"the forge said \"[REDACTED:github_apps.release]\" is unknown"}"#
                .to_owned(),
            r#"{"time":"2026-11-27T15:00:00Z","level":"info","message":"done"}"#.to_owned(),
        ])
    );
}

#[test]
fn the_variables_take_the_config_s_place_and_the_flags_take_theirs() {
    let vars = BTreeMap::from([(LOG_LEVEL, "error"), (LOG_FORMAT, "json")]);
    let var = |name: &str| vars.get(name).copied().map(Cow::Borrowed);
    let log = Log::of(
        &configured(Level::Info, LogFormat::Text),
        var,
        scrubber(),
        clock(),
    );
    let Ok(log) = log else {
        panic!("{log:?}");
    };
    assert_eq!(log.format(), LogFormat::Json);
    assert_eq!(
        log.lines(told()),
        vec![r#"{"time":"2026-11-27T15:00:00Z","level":"error","message":"stopped"}"#.to_owned()]
    );
    let flagged = log
        .clone()
        .flagged(Some(Level::Warn), Some(LogFormat::Text));
    assert_eq!(flagged.format(), LogFormat::Text);
    assert_eq!(
        flagged.lines(told()),
        vec!["a request was refused", "stopped"]
    );
    let unflagged = log.flagged(None, None);
    assert_eq!(unflagged.format(), LogFormat::Json);
    assert_eq!(unflagged.lines(told()).len(), 1);
}

#[test]
fn a_variable_naming_no_level_or_format_is_a_mistake_that_says_what_it_takes() {
    let config = herald_config::Log::default();
    let loud = BTreeMap::from([(LOG_LEVEL, "loud")]);
    assert_eq!(
        Log::of(
            &config,
            |name| loud.get(name).copied().map(Cow::Borrowed),
            scrubber(),
            clock()
        )
        .map(|_| ()),
        Err("HERALD_LOG_LEVEL is \"loud\"; it takes debug, info, warn, error".to_owned())
    );
    let yaml = BTreeMap::from([(LOG_FORMAT, "yaml")]);
    assert_eq!(
        Log::of(
            &config,
            |name| yaml.get(name).copied().map(Cow::Borrowed),
            scrubber(),
            clock()
        )
        .map(|_| ()),
        Err("HERALD_LOG_FORMAT is \"yaml\"; it takes text, json".to_owned())
    );
    assert_eq!(level("warn"), Ok(Level::Warn));
    assert_eq!(level("debug"), Ok(Level::Debug));
    assert_eq!(format("text"), Ok(LogFormat::Text));
}

#[test]
fn a_line_keeps_its_level_as_it_is_reworded_and_reads_as_its_words() {
    let told = Told::warn("refused").reworded(|text| format!("source: {text}"));
    assert_eq!(told, Told::at(Level::Warn, "source: refused"));
    assert_eq!(told, "source: refused");
    assert_ne!(told, "refused");
    assert_eq!(told, "source: refused".to_owned());
    assert_ne!(told, "refused".to_owned());
}

#[test]
fn the_scrubber_a_log_holds_is_the_one_it_was_given() {
    let given = herald_ports::scrubber(NonZeroUsize::MIN);
    let log = Log::of(
        &herald_config::Log::default(),
        |_| None,
        given.clone(),
        clock(),
    );
    given.keep(&Secret::named("ONE", "x"));
    assert_eq!(
        log.map(|log| log.scrubber().scrubbed("x")),
        Ok("[REDACTED:ONE]".to_owned())
    );
}

#[test]
fn a_log_before_any_config_takes_the_level_and_format_the_variables_name_and_else_the_defaults() {
    let vars = BTreeMap::from([(LOG_LEVEL, "error"), (LOG_FORMAT, "json")]);
    let named = Log::unconfigured(|name| vars.get(name).copied().map(Cow::Borrowed), clock());
    assert_eq!(named.format(), LogFormat::Json);
    assert_eq!(
        named.lines(told()),
        vec![r#"{"time":"2026-11-27T15:00:00Z","level":"error","message":"stopped"}"#.to_owned()]
    );
    let wrong = BTreeMap::from([(LOG_LEVEL, "loud"), (LOG_FORMAT, "yaml")]);
    let defaults = Log::unconfigured(|name| wrong.get(name).copied().map(Cow::Borrowed), clock());
    assert_eq!(defaults.format(), LogFormat::Text);
    assert_eq!(defaults.lines(told()).len(), 3);
}

#[test]
fn a_log_says_once_where_its_scrubber_holds_more_values_than_many() {
    let scrubber = scrubber();
    for index in 0..=Learned::MANY_VALUES.get() {
        scrubber.keep(&Secret::named("MANY", format!("value-{index:08}")));
    }
    let log = Log::of(&herald_config::Log::default(), |_| None, scrubber, clock());
    let Ok(log) = log else {
        panic!("{log:?}");
    };
    let lines = log.lines([Told::info("polled")]);
    assert_eq!(
        lines,
        [
            format!(
                "herald holds {} secret values to scrub, more than [log] scrub_warn_past, {}; each is still scrubbed until it can no longer be valid, and scrub_warn_past may be raised where a run sends this many",
                Learned::MANY_VALUES.get() + 1,
                Learned::MANY_VALUES.get()
            ),
            "polled".to_owned()
        ]
    );
    assert_eq!(log.lines([Told::info("polled")]), ["polled"]);
}

#[test]
fn a_log_whose_config_lowers_many_says_so_past_it() {
    let config = herald_config::Log {
        scrub_warn_past: NonZeroUsize::new(1).unwrap(),
        ..herald_config::Log::default()
    };
    let scrubber = config.scrubber();
    for name in ["FIRST", "SECOND"] {
        scrubber.keep(&Secret::named(name, format!("{name}-value-held")));
    }
    let Ok(log) = Log::of(&config, |_| None, scrubber, clock()) else {
        panic!("a log of a config lowering many");
    };
    assert_eq!(
        log.crowded().map(|told| told.text),
        Some("herald holds 2 secret values to scrub, more than [log] scrub_warn_past, 1; each is still scrubbed until it can no longer be valid, and scrub_warn_past may be raised where a run sends this many".to_owned())
    );
}

#[test]
fn a_log_reads_as_its_level_format_and_scrubber_and_never_its_clock() {
    let log = Log::unconfigured(|_| None, clock());
    let read = format!("{log:?}");
    assert!(
        read.starts_with("Log { level: Info, format: Text, scrubber: "),
        "{read}"
    );
    assert!(read.ends_with(", heard: Heard(false), .. }"), "{read}");
    assert!(!read.contains("FakeClock"), "{read}");
}

/// A connection whose every request takes 7 ms of `clock`, answered with
/// the status it holds, or with none.
struct Taking(FakeClock, Option<u16>);

impl Http for Taking {
    fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.0.advance(jiff::SignedDuration::from_millis(7));
        std::future::ready(
            self.1
                .map(|status| Response::new(status, Headers::new(), Vec::new()))
                .ok_or(herald_testing::late()),
        )
    }
}

#[test]
fn a_log_hears_a_run_only_where_it_writes_debug_lines() {
    let debug = |name: &str| (name == LOG_LEVEL).then_some(Cow::Borrowed("debug"));
    let info = Log::unconfigured(|_| None, clock());
    assert!(!info.heard().hears());
    assert!(Log::unconfigured(debug, clock()).heard().hears());
    assert!(
        info.clone()
            .flagged(Some(Level::Debug), None)
            .heard()
            .hears()
    );
    let flagged = Log::unconfigured(debug, clock()).flagged(Some(Level::Info), None);
    assert!(!flagged.heard().hears());
    for (level, hears) in [(Level::Debug, true), (Level::Info, false)] {
        let configured = configured(level, LogFormat::Text);
        let Ok(log) = Log::of(&configured, |_| None, scrubber(), clock()) else {
            panic!("a log of {level:?}");
        };
        assert_eq!(log.heard().hears(), hears, "{level:?}");
    }
    let hearing = info.hearing(Log::unconfigured(debug, clock()).heard().clone());
    assert!(hearing.heard().hears());
    hearing.heard().wrote("ledger");
    assert_eq!(hearing.lines([]), Vec::<String>::new());
    assert_eq!(hearing.heard().stored(), None);
}

#[test]
fn a_log_at_debug_writes_what_it_heard_before_its_lines_and_what_the_store_did_after() {
    let clock = clock();
    let log = Log::unconfigured(
        |name| (name == LOG_LEVEL).then_some(Cow::Borrowed("debug")),
        clock.clone(),
    );
    let heard = log.heard();
    heard.keeping("sqlite");
    heard.wrote("ledger");
    heard.read("cursors");
    heard.passed(Passed {
        source: SourceName::new("gate"),
        event: "v1".to_owned(),
        route: RouteId::new("r"),
        by: FilterKey::Kinds,
    });
    let request = || Request::new(Method::Post, SecretText::plain("https://a.example/x?q"));
    let sent = pollster::block_on(async {
        (
            heard
                .sending(&Taking(clock.clone(), Some(204)), request())
                .await
                .is_ok(),
            heard
                .sending(&Taking(clock.clone(), None), request())
                .await
                .is_err(),
        )
    });
    assert_eq!(sent, (true, true));
    assert_eq!(
        log.lines([Told::info("polled")]),
        [
            "gate v1: the route r passed it over by its kinds",
            "POST a.example: 204 in 7 ms",
            "POST a.example: no answer, after 7 ms",
            "polled",
            "store sqlite: cursors read 1, written 0; ledger read 0, written 1",
        ]
    );
    assert_eq!(log.lines([]), ["store sqlite: no record read or written"]);
    assert_eq!(log.noted(), Vec::<Told>::new());
    assert_eq!(log.stored().map(|told| told.level), Some(Level::Debug));
}

#[test]
fn an_activity_entry_not_kept_is_said_once_before_what_the_run_did() {
    let missed = herald_flows::Missed::default();
    let log = Log::unconfigured(|_| None, clock()).missing(missed.clone());
    assert_eq!(log.lines([Told::info("ran")]), ["ran"]);
    missed.missed("the store could not be reached: down".to_owned());
    assert_eq!(
        log.lines([Told::info("ran")]),
        [
            "herald could not keep what this run did in its activity record, so herald status does not show it: the store could not be reached: down",
            "ran"
        ]
    );
    assert_eq!(log.lines([Told::info("ran")]), ["ran"]);
    assert_eq!(log.missed().taken(), None);
}

#[test]
fn each_value_still_to_fill_is_said_once_before_what_the_run_did() {
    let log = Log::unconfigured(|_| None, clock())
        .unfilled(vec!["routes[0].channel is still to fill".to_owned()]);
    assert_eq!(
        log.lines([Told::info("ran")]),
        ["routes[0].channel is still to fill", "ran"]
    );
    assert_eq!(log.lines([Told::info("ran")]), ["ran"]);
}

#[test]
fn a_run_starts_by_saying_what_its_store_needs_where_it_needs_anything() {
    let needs = |store: &str| {
        let config = herald_config::load(
            "herald.toml",
            &format!("version = 1\n[store]\nkind = \"{store}\"\n"),
            &|_| Err(String::new()),
            &crate::kinds(),
        )
        .unwrap();
        let log = Log::unconfigured(|_| None, clock()).starting(crate::told::needing(&config));
        (
            log.lines([Told::info("ran")]),
            log.lines([Told::info("ran")]),
        )
    };
    let (first, second) = needs("dynamodb");
    assert_eq!(first.len(), 2);
    assert!(
        first[0].contains("multi-Region strong consistency (MRSC)"),
        "{first:?}"
    );
    assert_eq!(second, ["ran"]);
    assert_eq!(needs("markers").0, ["ran"]);
}

#[test]
fn a_value_handed_to_the_log_is_left_where_it_stands_alone() {
    let shown = format!("ghs_{}", "h8Kp".repeat(9));
    let handed = herald_ports::Handed::default();
    handed.hand(&shown);
    let lines = |handing: bool| {
        let log = Log::of(
            &configured(Level::Info, LogFormat::Json),
            |_| None,
            scrubber(),
            clock(),
        )
        .unwrap();
        let log = if handing {
            log.handing(handed.clone())
        } else {
            log
        };
        log.lines([Told::info(format!("shown {shown}"))]).join("\n")
    };
    assert!(lines(true).contains(&shown), "{}", lines(true));
    assert!(!lines(false).contains(&shown), "{}", lines(false));
}
