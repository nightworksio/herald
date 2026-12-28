//! Which routes herald has, and which of them a config serves.

use std::collections::BTreeSet;

use herald_flows::Route;
use lunarlight_http::PathTemplate;

use super::*;

/// The routes every config serves.
const ALWAYS: usize = 26;

/// The routes `more`, added to the config's text, serves beside those every
/// config serves, on a host that keeps the store's database where `keeps`
/// says so.
fn served(more: &str, keeps: bool) -> Vec<Route> {
    let text = format!("{}{more}", config_text());
    let config = load(
        "herald.toml",
        &text,
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    let (some, always): (Vec<Route>, Vec<Route>) = Route::ALL
        .into_iter()
        .filter(|route| route.served(&config, keeps))
        .partition(|route| {
            matches!(
                route,
                Route::Root
                    | Route::Releases
                    | Route::ReleasesOf
                    | Route::Status
                    | Route::StatusJson
                    | Route::StatusStyle
                    | Route::SignInByDevice
                    | Route::SignInDone
                    | Route::SignInByRedirect
                    | Route::SignedIn
                    | Route::Store
            )
        });
    assert_eq!(always.len(), ALWAYS);
    some
}

fn signing_in(flows: &str) -> Vec<Route> {
    let redirect = flows.contains("redirect");
    let secret = if redirect {
        "client_secret = { secret = \"HERALD_STATUS_CLIENT\" }\n"
    } else {
        ""
    };
    served(
        &format!(
            "[server]\nroot = \"none\"\nurl = \"https://herald.example/\"\n[status]\nserve = true\naccess = \"sign-in\"\n[status.sign_in]\nsource = \"gate\"\nclient_id = \"Iv23liStatus\"\n{secret}flows = {flows}\n"
        ),
        false,
    )
}

#[test]
fn each_route_is_a_method_and_a_template_no_other_has() {
    let mut seen = BTreeSet::new();
    for route in Route::ALL {
        let template: PathTemplate = route.template().parse().unwrap();
        assert_eq!(template.as_str(), route.template());
        assert!(
            seen.insert((route.method().as_str(), route.template())),
            "{route:?}"
        );
    }
    assert_eq!(seen.len(), Route::ALL.len());
}

#[test]
fn a_page_is_a_route_where_the_config_serves_it() {
    let front = [Route::Root, Route::Releases, Route::ReleasesOf];
    assert_eq!(served("", false), front);
    assert_eq!(served("[server]\nroot = \"none\"\n", false), []);
    assert_eq!(
        served(
            "[server]\nroot = { redirect = \"https://example.com/\" }\n",
            false
        ),
        [Route::Root]
    );
}

#[test]
fn a_sign_in_is_a_route_by_the_flows_the_status_page_offers() {
    let status = [Route::Status, Route::StatusJson, Route::StatusStyle];
    let device = [Route::SignInByDevice, Route::SignInDone];
    let redirect = [Route::SignInByRedirect, Route::SignedIn];
    assert_eq!(
        signing_in("[\"device\"]"),
        [&status[..], &device[..]].concat()
    );
    assert_eq!(
        signing_in("[\"redirect\"]"),
        [&status[..], &redirect[..]].concat()
    );
    assert_eq!(
        signing_in("[\"device\", \"redirect\"]"),
        [&status[..], &device[..], &redirect[..]].concat()
    );
}

#[test]
fn the_store_is_a_route_where_the_host_keeps_its_database() {
    assert_eq!(served("[server]\nroot = \"none\"\n", true), [Route::Store]);
}

#[test]
fn a_route_the_config_does_not_serve_is_answered_as_one_herald_does_not() {
    let mut world = World::new(Script::default());
    world.config.server.root = herald_config::Root::Nothing;
    for route in [Route::Root, Route::SignedIn, Route::Store] {
        let answered = world.serving(|serving| {
            pollster::block_on(herald_flows::answer(
                serving,
                (route, &[]),
                &get(route.template()),
            ))
        });
        assert_eq!(answered.reply.status, 404, "{route:?}");
    }
}
