use herald_kinds::{Fault, SourceConfig, SourceKind, declares};
use herald_ports::Response;
use herald_testing::{ScriptedHttp, undeclared, unwritten};

use super::*;

fn options(url: &str) -> FeedOptions {
    FeedOptions {
        url: url.to_owned(),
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
