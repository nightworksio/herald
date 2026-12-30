use herald_core::Entry;
use herald_testing::sample;

use super::*;
use crate::options::RouteOptions;

const HOOK: &str = "https://discord.com/api/webhooks/1/x";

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

fn hook(url: &str) -> Credential {
    Credential::Webhook(Secret::named("HOOK", url))
}

#[test]
fn a_route_posts_to_its_channel_its_forum_or_its_webhook() {
    let token = || Credential::Bot(Secret::stand_in("TOKEN"));
    for (credential, forum, hooked) in [
        (token(), false, false),
        (token(), true, false),
        (hook(HOOK), false, true),
        (hook(HOOK), true, true),
    ] {
        let target = posting(&discord(credential, forum)).unwrap();
        assert_eq!((target.is_forum(), target.is_webhook()), (forum, hooked));
        assert!(target.replaces_fragments());
        assert_eq!((target.marks_links(), target.is_sealed()), (hooked, hooked));
    }
}

#[test]
fn a_channel_that_names_nothing_is_no_target() {
    for channel in ["..", "general"] {
        let route = RouteOptions {
            channel: Some(channel.to_owned()),
            ..RouteOptions::default()
        };
        let credential = Credential::Bot(Secret::stand_in("TOKEN"));
        assert_eq!(
            posting(&Discord::new(credential, route, None))
                .unwrap_err()
                .to_string(),
            "Discord: the channel, the room or the topic is not one the vendor names"
        );
    }
}

/// The URL the sample announcement is posted to through the webhook at
/// `url`, whole and as a preview shows it.
fn posted(url: &str) -> (String, String) {
    let announcement = sample::announcement();
    let request = discord(hook(url), false)
        .request(
            &herald_core::Step::Post,
            &announcement,
            &herald_core::Delivery::default(),
            &Entry::new(announcement.key),
        )
        .unwrap();
    (request.url.expose().to_string(), request.url.redacted())
}

#[test]
fn a_post_goes_to_the_webhook_and_shows_its_secret_s_name_alone() {
    assert_eq!(
        posted(HOOK),
        (
            format!("{HOOK}?wait=true&with_components=true"),
            "[REDACTED:HOOK]?wait=true&with_components=true".to_owned()
        )
    );
    assert_eq!(
        posted(&format!("{HOOK}?thread_id=2")).0,
        format!("{HOOK}?thread_id=2&wait=true&with_components=true")
    );
}

#[test]
fn a_secret_that_holds_no_url_is_no_webhook() {
    assert_eq!(
        posting(&discord(hook("not a url"), false))
            .unwrap_err()
            .to_string(),
        "Discord: the URL is not https, or plain http to this machine, or has a login or a fragment"
    );
}
