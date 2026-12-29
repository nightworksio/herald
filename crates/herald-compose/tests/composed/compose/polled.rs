//! A poll composed: each sweep heard once, and no source taken and no
//! store request waited on past the run's deadline.

use std::sync::Mutex;

use herald_flows::Swept;

use super::*;

fn gated() -> Config {
    let text = "version = 1\n[store]\nkind = \"git-branch\"\nkey = { secret = \"HERALD_STORE_KEY\" }\n[sources.gate]\nkind = \"github\"\nrepository = \"cli/cli\"\n";
    load(
        "herald.toml",
        text,
        &|_| Err(String::new()),
        &herald_compose::kinds(),
    )
    .unwrap()
}

#[test]
fn each_sweep_of_a_poll_is_heard_once() {
    let composed =
        pollster::block_on(Composed::new(github(), gated(), NODE, Uses::Serves, "test")).unwrap();
    let heard = Mutex::new(Vec::new());
    let swept = pollster::block_on(
        composed.poll_heard(&|swept: &Swept| heard.lock().unwrap().push(swept.clone())),
    );
    assert_eq!(swept.len(), 1);
    assert_eq!(heard.into_inner().unwrap(), swept);
}

#[test]
fn a_poll_takes_no_source_once_the_run_s_deadline_is_too_near() {
    let host = github();
    let clock = host.clock.clone();
    let composed =
        pollster::block_on(Composed::new(host, gated(), NODE, Uses::Serves, "test")).unwrap();
    let late = async { clock.advance(jiff::SignedDuration::from_hours(24)) };
    let (swept, ()) = pollster::block_on(futures_util::future::join(composed.poll(), late));
    assert_eq!(swept.len(), 1);
    assert!(
        matches!(
            &swept[0].outcome,
            Sweep::Stopped(Stop::Limit(why)) if why.contains("was left of the run's time")
        ),
        "{swept:?}"
    );
    let swept = pollster::block_on(composed.poll());
    assert!(
        !matches!(&swept[0].outcome, Sweep::Stopped(Stop::Limit(_))),
        "{swept:?}"
    );
}

#[test]
fn a_store_request_takes_no_wait_to_be_sent_again_past_the_run_s_deadline() {
    let timer = Arc::new(FakeTimer::default());
    let host = Hosting {
        timer: Some(Arc::clone(&timer)),
        answers: Answering::unavailable("/contents/_standings%252Ejson/value"),
        ..github()
    };
    let clock = host.clock.clone();
    let composed =
        pollster::block_on(Composed::new(host, gated(), NODE, Uses::Serves, "test")).unwrap();
    pollster::block_on(composed.poll());
    let waited = timer.waited().len();
    assert!(waited > 0);
    let late = async { clock.advance(jiff::SignedDuration::from_hours(24)) };
    pollster::block_on(futures_util::future::join(composed.poll(), late));
    assert_eq!(timer.waited().len(), waited);
}
