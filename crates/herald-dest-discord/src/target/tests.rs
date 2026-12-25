use herald_core::{Announcement, Delivery};
use herald_ports::Credential;
use herald_testing::sample;
use lunarlight_http::Method;

use super::*;
use crate::options::RouteOptions;

fn discord(credential: Credential, forum: bool) -> Discord {
    Discord::new(
        credential,
        RouteOptions {
            channel: Some("7".to_owned()),
            forum,
            ..RouteOptions::default()
        },
        None,
    )
}

fn hook() -> Secret<String> {
    Secret::named("HOOK", "https://discord.com/api/webhooks/1/x")
}

#[test]
fn a_route_posts_to_its_channel_its_forum_or_its_webhook() {
    let token = || Credential::Bot(Secret::stand_in("TOKEN"));
    for (credential, forum, hooked) in [
        (token(), false, false),
        (token(), true, false),
        (Credential::Webhook(hook()), false, true),
        (Credential::Webhook(hook()), true, true),
    ] {
        let target = posting(&discord(credential, forum)).unwrap();
        assert_eq!((target.is_forum(), target.is_webhook()), (forum, hooked));
    }
}

#[test]
fn a_channel_that_names_nothing_is_no_target() {
    let route = |channel: &str| {
        let route = RouteOptions {
            channel: Some(channel.to_owned()),
            ..RouteOptions::default()
        };
        let credential = Credential::Bot(Secret::stand_in("TOKEN"));
        posting(&Discord::new(credential, route, None))
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        route(".."),
        "the Discord id in the request's path is empty or a dot segment, which names nothing in a URL path, so this step is not taken"
    );
    assert_eq!(
        route("general"),
        "Discord: the channel, the room or the topic is not one the vendor names"
    );
}

#[test]
fn a_request_goes_to_the_webhook_with_its_query_whole() {
    let discord = discord(Credential::Webhook(hook()), false);
    let request = |rest: &str| {
        Request::new(
            Method::Patch,
            SecretText::plain(format!("{UNADDRESSED}{rest}")),
        )
    };
    let shown = |rest: &str, buttons: bool| {
        let request = addressed(&hook(), request(rest), buttons).unwrap();
        (request.url.redacted(), request.url.expose().to_string())
    };
    for (rest, buttons, query) in [
        ("?wait=true", false, "?wait=true"),
        ("/messages/1", false, "/messages/1"),
        ("/messages/1", true, "/messages/1?with_components=true"),
        (
            "/messages/1?thread_id=2",
            true,
            "/messages/1?thread_id=2&with_components=true",
        ),
    ] {
        assert_eq!(
            shown(rest, buttons),
            (
                format!("[REDACTED:HOOK]{query}"),
                format!("https://discord.com/api/webhooks/1/x{query}")
            )
        );
    }
    let elsewhere = Request::new(Method::Post, SecretText::plain("https://other.example/x"));
    assert_eq!(
        addressed(&hook(), elsewhere, false).unwrap_err(),
        Untaken::Unwritten(ELSEWHERE.to_owned())
    );
    let thread =
        crate::post::thread(&discord, &sample::announcement(), &Delivery::default()).unwrap();
    let written = hooked(&discord, false)
        .unwrap()
        .request(&thread, 0, &[])
        .unwrap();
    assert!(written.url.expose().starts_with(UNADDRESSED));
}

#[test]
fn a_post_written_to_the_webhook_leads_to_its_link_only_where_it_has_one() {
    let discord = discord(Credential::Webhook(hook()), false);
    let linked = sample::announcement();
    let link = linked.link.clone().unwrap();
    let unlinked = Announcement {
        link: None,
        ..sample::announcement()
    };
    let led = |announcement: &Announcement| {
        let thread = crate::post::thread(&discord, announcement, &Delivery::default()).unwrap();
        let request = hooked(&discord, false)
            .unwrap()
            .request(&thread, 0, &[])
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&request.body).unwrap();
        body["embeds"][0]["url"].as_str().map(ToOwned::to_owned)
    };
    assert!(led(&linked).is_some_and(|url| url.starts_with(&link)));
    assert_eq!(led(&unlinked), None);
}
