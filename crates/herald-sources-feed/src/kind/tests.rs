use herald_kinds::{Fault, SourceConfig, SourceKind, declares};
use herald_ports::Response;
use herald_testing::{ScriptedHttp, undeclared, unwritten};

use super::*;

fn options(url: &str) -> FeedOptions {
    FeedOptions {
        url: url.into(),
        backfill: 4,
        ..FeedOptions::default()
    }
}

#[test]
fn a_feed_is_a_kind_of_source_and_polls_its_url() {
    let feed = FeedKind::checked(options("https://blog.example/feed.xml")).unwrap();
    assert_eq!(FeedKind::NAME, "feed");
    assert_eq!(feed.kind(), "feed");
    assert_eq!(feed.token(), None);
    assert_eq!(feed.kinds(), &[Kind::FEED_ENTRY]);
    assert_eq!(feed.backfill(), 4);
    let herald_kinds::Polling::One(poll) = feed.poller(None, false) else {
        panic!("a source of one is polled as one");
    };
    assert_eq!(poll.api(), Feed::new(&feed).api());
    assert_eq!(poll.remembered(), feed.reading().remembered);
}

#[test]
fn a_feed_that_is_no_web_address_keeps_the_source_out() {
    let refused = options("not a url");
    assert_eq!(
        FeedKind::checked(refused.clone()).unwrap_err(),
        Fault::here(refused.check().unwrap_err())
    );
}

#[test]
fn every_request_a_poll_makes_is_declared_and_every_declared_path_is_in_its_code() {
    let feed = FeedKind::checked(options("https://blog.example/feed.xml")).unwrap();
    let herald_kinds::Polling::One(poll) = feed.poller(None, false) else {
        panic!("a source of one is polled as one");
    };
    let http = ScriptedHttp::new(vec![Response {
        status: 304,
        headers: Vec::new(),
        body: Vec::new(),
    }]);
    pollster::block_on(poll.polled(&http, None, jiff::Timestamp::UNIX_EPOCH)).unwrap();
    assert_eq!(http.called().len(), 1);
    assert_eq!(
        undeclared(&http.called(), |method, path| declares(
            FeedKind::PERMITS,
            method,
            path
        )),
        Vec::<String>::new()
    );
    let paths = FeedKind::PERMITS
        .iter()
        .flat_map(|permit| permit.calls)
        .map(|call| call.path);
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert_eq!(unwritten(paths, &[&src]).unwrap(), Vec::<String>::new());
}

fn secret_options() -> FeedOptions {
    toml::from_str("url = { secret = \"PRIVATE_FEED\" }").unwrap()
}

#[test]
fn a_feed_s_url_is_written_or_named_by_the_secret_holding_it() {
    let written: FeedOptions = toml::from_str("url = \"https://blog.example/feed.xml\"").unwrap();
    assert_eq!(
        written.url,
        FeedUrl::Plain("https://blog.example/feed.xml".to_owned())
    );
    assert_eq!(written.token(), None);
    assert_eq!(written.projects(), ["blog.example"]);
    let held = secret_options();
    assert_eq!(
        held.url,
        FeedUrl::Secret(SecretRef {
            secret: "PRIVATE_FEED".to_owned()
        })
    );
    assert_eq!(
        held.token().map(|named| named.secret.as_str()),
        Some("PRIVATE_FEED")
    );
    assert_eq!(held.check(), Ok(()));
    assert_eq!(held.projects(), Vec::<String>::new());
    for refused in [
        "url = { secret = \"\" }",
        "url = { value = \"https://feed.example/?token=hunter2\" }",
        "url = { secret = \"A\", token = \"hunter2\" }",
    ] {
        let error = toml::from_str::<FeedOptions>(refused).unwrap_err();
        assert_eq!(error.message(), herald_core::SECRET_FORM, "{refused}");
    }
    let error = toml::from_str::<FeedOptions>("url = 7")
        .unwrap_err()
        .message()
        .to_owned();
    assert!(error.contains("the feed's URL, or { secret"), "{error}");
}

#[test]
fn a_feed_read_from_a_secret_is_asked_as_a_secret_at_its_origin_and_shown_by_the_secret_s_name() {
    let held = secret_options();
    let url = herald_ports::Secret::new(
        "PRIVATE_FEED",
        " https://me:pw@forge.example:8443/me.private.atom?token=hunter2 ",
    );
    let credential = herald_kinds::Credential::Named(url);
    let herald_kinds::Polling::One(poll) = held.poller(Some(credential), false) else {
        panic!("a source of one is polled as one");
    };
    assert_eq!(poll.api(), "https://forge.example:8443");
    let shown = format!("{poll:?}");
    assert!(
        !shown.contains("hunter2") && !shown.contains("me.private"),
        "{shown}"
    );
    assert!(shown.contains("«secret:PRIVATE_FEED»"), "{shown}");
    let feed = "<feed xmlns=\"http://www.w3.org/2005/Atom\"><entry><id>1</id><title>One</title>\
        <updated>2026-10-30T12:00:00Z</updated></entry></feed>";
    let http = ScriptedHttp::new(vec![
        Response {
            status: 304,
            headers: Vec::new(),
            body: Vec::new(),
        },
        Response {
            status: 200,
            headers: Vec::new(),
            body: feed.as_bytes().to_vec(),
        },
    ]);
    let polled = || pollster::block_on(poll.polled(&http, None, jiff::Timestamp::UNIX_EPOCH));
    assert_eq!(polled().unwrap(), None);
    let entries = polled().unwrap().unwrap();
    let identity = entries.events[0].identity().as_str();
    assert!(identity.starts_with("forge.example/feed/"), "{identity}");
    assert!(!identity.contains("hunter2"), "{identity}");
    let asked = http.requests();
    let request = asked.first().unwrap();
    assert_eq!(request.url.redacted(), "«secret:PRIVATE_FEED»");
    assert!(!request.to_string().contains("hunter2"));
}

#[test]
fn a_feed_whose_secret_is_unread_or_no_web_address_fails_its_poll_naming_the_secret_alone() {
    let held = secret_options();
    let herald_kinds::Polling::One(unread) = held.poller(None, false) else {
        panic!("a source of one is polled as one");
    };
    assert_eq!(unread.api(), "");
    let http = ScriptedHttp::new(Vec::new());
    let failed = pollster::block_on(unread.polled(&http, None, jiff::Timestamp::UNIX_EPOCH))
        .unwrap_err()
        .into_reason();
    assert!(
        failed.contains("the secret PRIVATE_FEED, which was not read"),
        "{failed}"
    );
    let wrong = herald_ports::Secret::new("PRIVATE_FEED", "ftp://feed.example/?token=hunter2");
    let herald_kinds::Polling::One(poll) =
        held.poller(Some(herald_kinds::Credential::Named(wrong)), false)
    else {
        panic!("a source of one is polled as one");
    };
    let failed = pollster::block_on(poll.polled(&http, None, jiff::Timestamp::UNIX_EPOCH))
        .unwrap_err()
        .into_reason();
    assert!(
        failed.contains("the secret PRIVATE_FEED holds no web address"),
        "{failed}"
    );
    assert!(!failed.contains("hunter2"), "{failed}");
    let herald_kinds::Polling::One(written) = options("ftp://feed.example/x").poller(None, false)
    else {
        panic!("a source of one is polled as one");
    };
    let failed = pollster::block_on(written.polled(&http, None, jiff::Timestamp::UNIX_EPOCH))
        .unwrap_err()
        .into_reason();
    assert!(
        failed.contains("\"ftp://feed.example/x\" is not a web address"),
        "{failed}"
    );
    assert_eq!(http.called(), Vec::new());
}

#[test]
fn the_doctor_notes_a_written_url_carrying_a_credential() {
    for carries in [
        "https://github.com/me.private.atom?token=abc",
        "https://gitlab.example/me.atom?Feed_Token=abc",
        "https://feed.example/x?a=1&SIGNATURE=s",
        "https://me:pw@feed.example/x",
    ] {
        assert_eq!(options(carries).notes(), [CREDENTIAL_NOTE], "{carries}");
    }
    for clear in [
        "https://feed.example/x?format=atom",
        "https://feed.example/token/x",
        "not a url",
    ] {
        assert_eq!(options(clear).notes(), Vec::<&str>::new(), "{clear}");
    }
    assert_eq!(secret_options().notes(), Vec::<&str>::new());
}

#[test]
fn the_online_doctor_notes_a_secret_feed_whose_query_holds_a_credential_and_leaves_guard_path_unset()
 {
    let url = herald_ports::Secret::new(
        "PRIVATE_FEED",
        "https://forge.example/o/r.atom?token=hunter2hunter2",
    );
    let herald_kinds::Polling::One(poll) =
        secret_options().poller(Some(herald_kinds::Credential::Named(url)), false)
    else {
        panic!("a source of one is polled as one");
    };
    let http = ScriptedHttp::new(Vec::new());
    let probed = pollster::block_on(poll.probed(&http));
    assert_eq!(
        probed
            .iter()
            .map(|probed| (probed.key, probed.note))
            .collect::<Vec<_>>(),
        [("guard_path", true)]
    );
    assert_eq!(http.requests().len(), 0);
}
