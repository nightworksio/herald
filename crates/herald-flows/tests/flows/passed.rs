use herald_config::Config;
use herald_core::{Event, FilterKey, RouteId, SourceName, Visibility};
use herald_flows::{Ports, announce, prepare};
use herald_ports::{Heard, Noted, Passed};
use herald_testing::{FakeClock, FakeSigner};

use crate::harness::*;

fn heard(config: &Config, event: &Event) -> Vec<Noted> {
    let store = healthy();
    let script = Script::answering(&[]);
    let prepared = pollster::block_on(prepare(
        config,
        &secrets(),
        &FakeSigner,
        herald_config::Uses::Polls,
    ))
    .unwrap();
    let heard = Heard::hearing(FakeClock::at(NOON));
    let connected = prepared
        .connect(|_| Ok::<_, ()>(script.clone()))
        .unwrap()
        .hearing(heard.clone());
    let ports = Ports {
        streams: &herald_ports::Unstreamed,
        timer: None,
        recorded: None,
        store: &store,
        clock: &FakeClock::at(NOON),
        signer: &FakeSigner,
        budget: herald_flows::Budget::UNBOUNDED,
    };
    let announced = pollster::block_on(announce(
        config,
        &connected,
        &ports,
        &SourceName::new("gate"),
        event,
        "r1",
    ));
    assert_eq!(announced, []);
    assert_eq!(script.asked(), Vec::<Vec<(String, String)>>::new());
    heard.noted()
}

#[test]
fn a_route_passing_over_a_public_event_is_heard_with_the_key_that_did_and_a_private_one_is_not() {
    let pre_only = r#"prereleases = "only""#;
    let passed = Noted::Passing(Passed {
        source: SourceName::new("gate"),
        event: "1.0.0".to_owned(),
        route: RouteId::new("releases"),
        by: FilterKey::Prereleases,
    });
    assert_eq!(
        heard(&config(pre_only), &event("1.0.0")),
        std::slice::from_ref(&passed)
    );
    let private = private_config(pre_only);
    assert_eq!(heard(&private, &event("1.0.0")), [passed]);
    let unseen = event("1.0.0").seen_as(Visibility::Private);
    assert_eq!(heard(&private, &unseen), []);
    let versions = r#"versions = "2.*""#;
    assert!(matches!(
        heard(&config(versions), &event("1.0.0"))[..],
        [Noted::Passing(Passed {
            by: FilterKey::Versions,
            ..
        })]
    ));
}
