use herald_core::Refusal;
use herald_flows::{
    Admission, Checking, Posting, Rejected, Verified, admitted, released, verified,
};
use herald_ports::StoreError;
use herald_testing::{FakeStore, FakeVerifier};
use jiff::Timestamp;
use lunarlight_webhook::{Refused, Scheme};

use crate::harness::Refusing;
use crate::inbound::checking;

/// A dead signature beside the fake verifier's signature of
/// `msg.1800000000.` and the body, keyed by the bytes 00 01.
const ROTATED: &str = "v1,AAAA v1,SG1hY1NoYTI1NnwAAXxtc2cuMTgwMDAwMDAwMC57InplbiI6IktlZXAgaXQgbG9naWNhbGx5IGF3ZXNvbWUuIn0=";

const BODY: &[u8] = b"{\"zen\":\"Keep it logically awesome.\"}";

/// The endpoint a request is posted to.
const ENDPOINT: &str = "sources.gate";

fn now() -> Timestamp {
    Timestamp::from_second(1_800_000_000).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    lunarlight_crypto::encode_hex(bytes)
}

fn checked(scheme: Scheme<'static>, key: &str, headers: &[(&str, &str)]) -> Result<(), Rejected> {
    pollster::block_on(verified(
        &FakeVerifier,
        Posting {
            to: ENDPOINT,
            scheme,
            key,
        },
        headers,
        BODY,
        checking(now()),
    ))
    .map(|_| ())
}

#[test]
fn a_webhook_signed_with_the_shared_secret_is_let_through() {
    let signed = format!(
        "sha256={}",
        hex(&[b"HmacSha256|secret|".as_slice(), BODY].concat())
    );
    assert_eq!(
        checked(
            herald_sources_forge::Forge::GitHub.scheme(),
            "secret",
            &[("X-Hub-Signature-256", &signed)]
        ),
        Ok(())
    );
}

#[test]
fn a_webhook_signed_with_another_secret_is_forged() {
    let signed = format!(
        "sha256={}",
        hex(&[b"HmacSha256|other|".as_slice(), BODY].concat())
    );
    let rejected = checked(
        herald_sources_forge::Forge::GitHub.scheme(),
        "secret",
        &[("X-Hub-Signature-256", &signed)],
    );
    assert_eq!(rejected, Err(Rejected::Forged));
    assert_eq!(
        rejected.unwrap_err().to_string(),
        "the request's signature is not its sender's"
    );
}

#[test]
fn a_discord_interaction_is_checked_as_ed25519_over_its_timestamp_and_body() {
    let message = [b"1800000000".as_slice(), BODY].concat();
    let signed = hex(&[b"Ed25519|".as_slice(), &[0x0a; 32], b"|", &message].concat());
    let headers = [
        ("X-Signature-Ed25519", signed.as_str()),
        ("X-Signature-Timestamp", "1800000000"),
    ];
    assert_eq!(
        checked(herald_dest_discord::SCHEME, &"0a".repeat(32), &headers),
        Ok(())
    );
}

#[test]
fn a_discord_interaction_delivered_twice_is_a_replay() {
    let message = [b"1800000000".as_slice(), BODY].concat();
    let signed = hex(&[b"Ed25519|".as_slice(), &[0x0a; 32], b"|", &message].concat());
    let headers = [
        ("X-Signature-Ed25519", signed.as_str()),
        ("X-Signature-Timestamp", "1800000000"),
    ];
    let store = FakeStore::default();
    let delivery = || {
        pollster::block_on(async {
            let verified = verified(
                &FakeVerifier,
                Posting {
                    to: ENDPOINT,
                    scheme: herald_dest_discord::SCHEME,
                    key: &"0a".repeat(32),
                },
                &headers,
                BODY,
                checking(now()),
            )
            .await?;
            admitted(
                &store,
                Admission::Once,
                herald_dest_discord::SCHEME.name(),
                &verified,
                now(),
            )
            .await
        })
    };
    assert_eq!(delivery(), Ok(()));
    assert_eq!(delivery(), Err(Rejected::Replayed));
}

#[test]
fn a_refused_request_is_never_checked_and_says_why() {
    let rejected = checked(herald_dest_slack::SCHEME, "secret", &[]);
    assert_eq!(
        rejected,
        Err(Rejected::Unread(Refused::Missing {
            what: "x-slack-signature".to_owned()
        }))
    );
    assert_eq!(
        rejected.unwrap_err().to_string(),
        "the delivery carries no x-slack-signature"
    );
}

#[test]
fn a_gitlab_webhook_holds_where_any_one_of_its_signatures_does() {
    let headers = [
        ("webhook-id", "msg"),
        ("webhook-timestamp", "1800000000"),
        ("webhook-signature", ROTATED),
    ];
    assert_eq!(
        checked(
            herald_sources_forge::Forge::GitLab.scheme(),
            "whsec_AAE=",
            &headers
        ),
        Ok(())
    );
    let only_bad = [
        ("webhook-id", "msg"),
        ("webhook-timestamp", "1800000000"),
        ("webhook-signature", "v1,AAAA"),
    ];
    assert_eq!(
        checked(
            herald_sources_forge::Forge::GitLab.scheme(),
            "whsec_AAE=",
            &only_bad
        ),
        Err(Rejected::Forged)
    );
}

#[test]
fn a_key_not_written_in_its_form_lets_nothing_through() {
    let headers = [
        ("webhook-id", "msg"),
        ("webhook-timestamp", "1800000000"),
        ("webhook-signature", ROTATED),
    ];
    for key in ["whsec_!!", "whsec_", ""] {
        let rejected = checked(herald_sources_forge::Forge::GitLab.scheme(), key, &headers);
        assert_eq!(rejected, Err(Rejected::Unkeyed), "{key}");
        assert_eq!(
            rejected.unwrap_err().to_string(),
            "the key the request is checked with is not written in its form, so no request is let through"
        );
    }
}

/// A Slack request signed at `stamp`, checked within `bounds`.
fn slack_at(stamp: i64, bounds: &herald_core::Inbound) -> Result<Verified, Rejected> {
    let stamp = stamp.to_string();
    let message = [format!("v0:{stamp}:").as_bytes(), BODY].concat();
    let signed = format!(
        "v0={}",
        hex(&[b"HmacSha256|secret|".as_slice(), &message].concat())
    );
    pollster::block_on(verified(
        &FakeVerifier,
        Posting {
            to: ENDPOINT,
            scheme: herald_dest_slack::SCHEME,
            key: "secret",
        },
        &[
            ("X-Slack-Signature", signed.as_str()),
            ("X-Slack-Request-Timestamp", stamp.as_str()),
        ],
        BODY,
        Checking { now: now(), bounds },
    ))
}

#[test]
fn a_signed_time_is_held_to_the_configs_replay_window_either_way() {
    let minute = herald_core::Inbound {
        replay_window: jiff::SignedDuration::from_mins(1),
        ..herald_core::Inbound::DEFAULT
    };
    for (bounds, window) in [
        (herald_core::Inbound::DEFAULT, 300),
        (minute, 60),
        (herald_core::Inbound::MOST, 1_200),
    ] {
        for inside in [-window, 0, window] {
            let taken = slack_at(1_800_000_000 + inside, &bounds);
            assert!(taken.is_ok(), "{window} {inside}");
        }
        for outside in [-window - 1, window + 1] {
            assert_eq!(
                slack_at(1_800_000_000 + outside, &bounds),
                Err(Rejected::Refused(Refusal::Stale {
                    window: bounds.replay_window
                })),
                "{window} {outside}"
            );
        }
    }
}

#[test]
fn a_time_outside_the_window_is_named_only_once_the_signature_holds() {
    let headers = [
        ("X-Slack-Signature", "v0=00"),
        ("X-Slack-Request-Timestamp", "1"),
    ];
    assert_eq!(
        checked(herald_dest_slack::SCHEME, "secret", &headers),
        Err(Rejected::Forged)
    );
}

#[test]
fn a_request_carrying_more_signatures_than_the_config_takes_is_refused_unchecked() {
    let most = herald_core::Inbound::DEFAULT.signatures;
    let holding = |dead: usize| {
        let signatures = [&vec!["v1,AAAA"; dead][..], &[&ROTATED["v1,AAAA ".len()..]]]
            .concat()
            .join(" ");
        checked(
            herald_sources_forge::Forge::GitLab.scheme(),
            "whsec_AAE=",
            &[
                ("webhook-id", "msg"),
                ("webhook-timestamp", "1800000000"),
                ("webhook-signature", &signatures),
            ],
        )
    };
    assert_eq!(holding(most - 1), Ok(()));
    assert_eq!(
        holding(most),
        Err(Rejected::Unread(Refused::Malformed {
            what: "webhook-signature".to_owned()
        }))
    );
}

#[test]
fn a_signature_sent_twice_is_refused() {
    let signed = format!(
        "sha256={}",
        hex(&[b"HmacSha256|secret|".as_slice(), BODY].concat())
    );
    let header = ("X-Hub-Signature-256", signed.as_str());
    let rejected = checked(
        herald_sources_forge::Forge::GitHub.scheme(),
        "secret",
        &[header, header],
    );
    assert_eq!(
        rejected.unwrap_err().to_string(),
        "the delivery carries x-hub-signature-256 more than once"
    );
}

#[test]
fn a_matrix_transaction_holds_only_with_the_homeserver_token() {
    assert_eq!(
        checked(
            herald_dest_matrix::SCHEME,
            "hs-token",
            &[("Authorization", "Bearer hs-token")]
        ),
        Ok(())
    );
    assert_eq!(
        checked(
            herald_dest_matrix::SCHEME,
            "hs-token",
            &[("Authorization", "Bearer as-token")]
        ),
        Err(Rejected::Forged)
    );
}

fn delivered(id: &str) -> Verified {
    Verified {
        delivery: Some(id.to_owned()),
        signer: None,
    }
}

/// What a GitHub webhook of [`BODY`], posted to `to` and signed with
/// `secret`, beside `more` headers, is delivered as.
fn github_delivery(to: &str, secret: &str, more: &[(&str, &str)]) -> Verified {
    let signed = format!(
        "sha256={}",
        hex(&[b"HmacSha256|", secret.as_bytes(), b"|", BODY].concat())
    );
    let headers = [&[("X-Hub-Signature-256", signed.as_str())], more].concat();
    pollster::block_on(verified(
        &FakeVerifier,
        Posting {
            to,
            scheme: herald_sources_forge::Forge::GitHub.scheme(),
            key: secret,
        },
        &headers,
        BODY,
        checking(now()),
    ))
    .unwrap()
}

#[test]
fn a_github_webhook_is_delivered_as_its_endpoint_and_what_it_signs() {
    let digest = lunarlight_crypto::Digest::of(BODY).hex();
    let own = delivered(&format!("{ENDPOINT}:github:{digest}"));
    assert_eq!(github_delivery(ENDPOINT, "secret", &[]), own);
    assert_eq!(
        github_delivery(ENDPOINT, "secret", &[("X-GitHub-Delivery", "a-fresh-id")]),
        own,
        "a header nothing signs renames no delivery"
    );
}

#[test]
fn one_webhook_posted_to_two_endpoints_is_a_delivery_to_each() {
    let store = FakeStore::default();
    let scheme = herald_sources_forge::Forge::GitHub.scheme();
    let posted = |to: &str, secret: &str| {
        pollster::block_on(admitted(
            &store,
            Admission::Once,
            scheme.name(),
            &github_delivery(to, secret, &[]),
            now(),
        ))
    };
    assert_eq!(posted("sources.gate", "one"), Ok(()));
    assert_eq!(posted("sources.other", "two"), Ok(()));
    assert_eq!(posted("sources.gate", "one"), Err(Rejected::Replayed));
}

#[test]
fn a_delivery_is_admitted_once_until_it_is_released() {
    let store = FakeStore::default();
    let admit = |verified: &Verified| {
        pollster::block_on(admitted(
            &store,
            Admission::Once,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            verified,
            now(),
        ))
    };
    assert_eq!(admit(&delivered("1")), Ok(()));
    assert_eq!(admit(&delivered("1")), Err(Rejected::Replayed));
    assert_eq!(
        pollster::block_on(admitted(
            &store,
            Admission::Again,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &delivered("1"),
            now()
        )),
        Ok(()),
        "a request handed in again is let through"
    );
    assert_eq!(Admission::default(), Admission::Once);
    assert_eq!(
        Rejected::Replayed.to_string(),
        "the request was delivered before, so it is taken for a replay"
    );
    assert_eq!(
        pollster::block_on(released(
            &store,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &delivered("1")
        )),
        Ok(())
    );
    assert_eq!(admit(&delivered("1")), Ok(()));
    let unnamed = Verified {
        delivery: None,
        signer: None,
    };
    assert_eq!(admit(&unnamed), Ok(()));
    assert_eq!(admit(&unnamed), Ok(()));
    assert_eq!(
        pollster::block_on(released(
            &store,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &unnamed
        )),
        Ok(())
    );
}

#[test]
fn a_store_keeping_no_deliveries_admits_every_one_and_the_ledger_skips_replays() {
    let store = Refusing(StoreError::Unsupported { what: "deliveries" });
    let verified = delivered("1");
    assert_eq!(
        pollster::block_on(admitted(
            &store,
            Admission::Once,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &verified,
            now()
        )),
        Ok(())
    );
    assert_eq!(
        pollster::block_on(released(
            &store,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &verified
        )),
        Ok(())
    );
}

#[test]
fn a_store_that_cannot_answer_lets_nothing_through() {
    let down = StoreError::Unavailable {
        reason: "down".to_owned(),
    };
    let store = Refusing(down.clone());
    let verified = delivered("1");
    let rejected = pollster::block_on(admitted(
        &store,
        Admission::Once,
        herald_sources_forge::Forge::GitHub.scheme().name(),
        &verified,
        now(),
    ));
    assert_eq!(
        rejected,
        Err(Rejected::Unadmitted {
            reason: down.to_string()
        })
    );
    assert_eq!(
        rejected.unwrap_err().to_string(),
        "the store could not say whether the request was delivered before, so it is not let through: the store could not be reached: down"
    );
    assert_eq!(
        pollster::block_on(released(
            &store,
            herald_sources_forge::Forge::GitHub.scheme().name(),
            &verified
        )),
        Err(down)
    );
}
