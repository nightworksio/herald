//! What doctor says of a route that cannot bring a post to an announcement
//! that changed: a Release after its tag, an edited Release, and a
//! deployment's later state, on a destination that cannot edit or a store
//! that keeps only markers (ADR-0034, ADR-0130).

use herald_config::Config;
use herald_flows::Here;

use super::{actions, loaded, on};

/// A config whose store is `store`, its destination `destination`, its
/// source announcing `signals`, and its route set as `route`.
fn revising(store: &str, destination: &str, signals: &str, route: &str) -> Config {
    let prefer = if signals.contains("tag") && signals.contains("release") {
        "prefer = \"first\""
    } else {
        ""
    };
    loaded(&format!(
        r#"version = 1
[store]
kind = "{store}"
[destinations.out]
{destination}
[sources.gate]
kind = "github"
repository = "o/r"
signals = {signals}
{prefer}
[[routes]]
id = "out"
sources = ["gate"]
destination = "out"
template = "t"
{route}
[templates.t]
title = "{{{{ event.title }}}}"
body = "{{{{ event.body }}}}"
"#
    ))
}

#[test]
fn a_route_that_cannot_edit_is_told_what_it_does_with_a_late_or_edited_release() {
    const HOOK: &str = "kind = \"slack\"\nwebhook = { secret = \"HERALD_SLACK_WEBHOOK\" }";
    const BOT: &str = "kind = \"slack\"\ntoken = { secret = \"HERALD_SLACK_TOKEN\" }";
    const BOTH: &str = "[\"release\", \"tag\"]";
    let noted = |config: &Config, said: &str| {
        on(config, &actions(), &Here::default())
            .notes
            .iter()
            .any(|note| note.starts_with("The route out") && note.contains(said))
    };
    let hooked = revising("sqlite", HOOK, BOTH, "edits = \"release\"");
    assert!(noted(
        &hooked,
        "posts a Release whose tag it announced anew"
    ));
    assert!(noted(
        &hooked,
        "leaves an edited Release as first announced"
    ));
    let quiet = revising("sqlite", HOOK, BOTH, "late_release = \"skip\"");
    assert!(!noted(&quiet, "anew"));
    assert!(!noted(&quiet, "edited"));
    let released = revising("sqlite", HOOK, "[\"release\"]", "");
    assert!(!noted(&released, "anew"));
    let tagged = revising("sqlite", HOOK, "[\"tag\"]", "edits = \"release\"");
    assert!(!noted(&tagged, "edited"));
    let bot = revising(
        "sqlite",
        BOT,
        BOTH,
        "channel = \"C0123456789\"\nedits = \"release\"",
    );
    assert!(!noted(&bot, "anew"));
    assert!(!noted(&bot, "edited"));
}

#[test]
fn the_markers_store_edits_no_post_and_posts_no_late_release_anew() {
    const BOT: &str = "kind = \"discord\"\ntoken = { secret = \"HERALD_DISCORD_TOKEN\" }";
    let noted = |config: &Config| {
        on(config, &actions(), &Here::default())
            .notes
            .iter()
            .any(|note| note.contains("the markers store keeps no record of what a post shows"))
    };
    let route = "channel = \"1566200000000000100\"";
    assert!(noted(&revising(
        "markers",
        BOT,
        "[\"release\", \"tag\"]",
        route
    )));
    assert!(noted(&revising(
        "markers",
        BOT,
        "[\"release\"]",
        &format!("{route}\nedits = \"release\"")
    )));
    assert!(!noted(&revising("markers", BOT, "[\"release\"]", route)));
    assert!(!noted(&revising(
        "markers",
        BOT,
        "[\"release\", \"tag\"]",
        &format!("{route}\nlate_release = \"skip\"")
    )));
}

#[test]
fn a_route_that_cannot_edit_a_deployment_s_post_to_each_state_is_told_so() {
    const HOOK: &str = "kind = \"slack\"\nwebhook = { secret = \"HERALD_SLACK_WEBHOOK\" }";
    const BOT: &str = "kind = \"discord\"\ntoken = { secret = \"HERALD_DISCORD_TOKEN\" }";
    const EACH: &str = "[\"deployment\"]\ndeployments = { announce = \"each\" }";
    const FINAL: &str = "[\"deployment\"]";
    let route = "channel = \"1566200000000000100\"";
    let noted = |config: &Config, said: &str| {
        on(config, &actions(), &Here::default())
            .notes
            .iter()
            .any(|note| note.starts_with("The route out") && note.contains(said))
    };
    let first = "leaves a deployment's post in the first state it announced";
    let markers = "edits no deployment's post to the states it reaches";
    assert!(noted(&revising("sqlite", HOOK, EACH, ""), first));
    assert!(!noted(&revising("sqlite", HOOK, FINAL, ""), first));
    assert!(!noted(&revising("sqlite", BOT, EACH, route), first));
    assert!(noted(&revising("markers", BOT, EACH, route), markers));
    assert!(!noted(&revising("markers", BOT, FINAL, route), markers));
}
