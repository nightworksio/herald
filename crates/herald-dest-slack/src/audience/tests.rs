use lunarlight_chat::Target;
use lunarlight_http::{Headers, Response};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::*;

/// Who may read a channel Slack describes with `flags` beside those of a
/// private one shared with no one.
fn described(flags: &Value, org_shared: OrgShared) -> Audience {
    let mut channel = json!({
        "is_private": true, "is_archived": false, "is_ext_shared": false, "is_shared": false,
    });
    for (name, flag) in flags.as_object().unwrap() {
        channel[name] = flag.clone();
    }
    let body = json!({ "ok": true, "channel": channel }).to_string();
    let target = Target::slack(Secret::stand_in("TOKEN"), "G01").unwrap();
    target
        .read_conversation(&Response::new(200, Headers::new(), body.into_bytes()))
        .map_or_else(
            |error| Audience::Unread(unsaid(&error)),
            |channel| read(channel, org_shared),
        )
}

#[test]
fn only_a_private_channel_shared_with_no_other_organization_is_private() {
    let across = json!({ "is_shared": true, "is_org_shared": true });
    for (flags, org_shared) in [
        (json!({}), OrgShared::Public),
        (json!({}), OrgShared::Private),
        (json!({ "is_archived": true }), OrgShared::Private),
        (across.clone(), OrgShared::Private),
    ] {
        assert_eq!(described(&flags, org_shared), Audience::Private, "{flags}");
    }
    for (flags, org_shared, why) in [
        (
            json!({ "is_private": false }),
            OrgShared::Private,
            "anyone in its workspace",
        ),
        (
            json!({ "is_ext_shared": true }),
            OrgShared::Private,
            "Slack Connect",
        ),
        (
            json!({ "is_pending_ext_shared": true }),
            OrgShared::Private,
            "Slack Connect",
        ),
        (across, OrgShared::Public, "org_shared = \"private\""),
        (
            json!({ "is_shared": true }),
            OrgShared::Private,
            "beyond its workspace",
        ),
    ] {
        let audience = described(&flags, org_shared);
        assert!(
            matches!(&audience, Audience::Public(said) if said.contains(why)),
            "{flags}: {audience:?}"
        );
    }
    for unsaid in ["is_private", "is_archived", "is_ext_shared", "is_shared"] {
        assert_eq!(
            described(&json!({ unsaid: null }), OrgShared::Private),
            Audience::Unread(
                "Slack did not say whether the channel is private and whom it is shared with"
                    .to_owned()
            ),
            "{unsaid}"
        );
    }
}

#[test]
fn an_answer_that_says_nothing_of_the_channel_is_named_by_what_slack_said() {
    let target = Target::slack(Secret::stand_in("TOKEN"), "G01").unwrap();
    for (status, body, said) in [
        (
            200,
            r#"{"ok":false,"error":"missing_scope","needed":"groups:read"}"#,
            SCOPELESS,
        ),
        (
            200,
            r#"{"ok":false,"error":"channel_not_found"}"#,
            "Slack would not say who may read the channel (channel_not_found)",
        ),
        (
            503,
            "<html>unavailable</html>",
            "Slack would not say who may read the channel, as it answered 503",
        ),
        (
            200,
            "<html>a proxy's page</html>",
            "Slack did not say whether the channel is private and whom it is shared with",
        ),
    ] {
        let answer = Response::new(status, Headers::new(), body.as_bytes().to_vec());
        let error = target.read_conversation(&answer).unwrap_err();
        assert_eq!(unsaid(&error), said, "{status} {body}");
    }
}
