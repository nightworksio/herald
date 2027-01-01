use lunarlight_forge::{Api, Flow as _, Step};
use lunarlight_http::{Headers, Response};
use serde_json::json;

use super::*;

const PIN: &str = "0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a0a";

/// The actions selected as GitHub answers them: its own where
/// `github_owned`, verified creators' where `verified`, and `patterns`.
fn answered(github_owned: bool, verified: bool, patterns: &[&str]) -> SelectedActions {
    let body = json!({
        "github_owned_allowed": github_owned,
        "verified_allowed": verified,
        "patterns_allowed": patterns,
    });
    let answer = Response::new(200, Headers::new(), body.to_string().into_bytes());
    let repository = Api::github().repository("o/r").unwrap();
    let Step::Done(Some(selected)) = repository
        .selected_actions()
        .unwrap()
        .answer(answer)
        .unwrap()
    else {
        panic!("no actions selected");
    };
    selected
}

fn selected(patterns: &[&str]) -> SelectedActions {
    answered(false, false, patterns)
}

fn herald(reference: Option<&str>) -> Run<'_> {
    Run {
        action: herald_action(),
        reference,
    }
}

#[test]
fn a_wildcard_matches_any_run_of_characters_slashes_and_ats_among_them() {
    assert!(globbed(b"monalisa/*", b"monalisa/octocat@v2"));
    assert!(globbed(b"*", b"nightworksio/herald@v1"));
    assert!(globbed(b"space-org*/*", b"space-org-two/action@v1"));
    assert!(globbed(b"*/octocat**@*", b"monalisa/octocat@v2"));
    assert!(!globbed(b"monalisa/*", b"monalisa"));
    assert!(!globbed(b"actions/*", b"nightworksio/herald@v1"));
    assert!(reached(b"nightworksio/herald@v1", b"nightworksio/herald@").contains(&true));
    assert!(!reached(b"actions/*", b"nightworksio/herald@").contains(&true));
}

#[test]
fn herald_is_allowed_by_every_pattern_that_takes_each_of_its_refs() {
    for patterns in [
        &["nightworksio/herald@*"][..],
        &["nightworksio/*"],
        &["*"],
        &["actions/*", "nightworksio/herald@*"],
    ] {
        assert_eq!(
            verdict(&selected(patterns), herald(None)),
            Verdict::Allowed,
            "{patterns:?}"
        );
    }
    assert_eq!(
        verdict(
            &selected(&[format!("nightworksio/herald@{PIN}").as_str()]),
            herald(Some(PIN))
        ),
        Verdict::Allowed
    );
}

#[test]
fn herald_named_by_no_pattern_or_blocked_by_one_is_refused() {
    assert_eq!(
        verdict(&selected(&["actions/*", "github/*"]), herald(None)),
        Verdict::Refused("their list names it in no pattern".to_owned())
    );
    assert_eq!(
        verdict(
            &selected(&["nightworksio/herald@v0.1.0"]),
            herald(Some(PIN))
        ),
        Verdict::Refused("their list names it in no pattern".to_owned())
    );
    assert_eq!(
        verdict(&selected(&["*", " !nightworksio/herald@* "]), herald(None)),
        Verdict::Refused("their list blocks it with \"!nightworksio/herald@*\"".to_owned())
    );
}

#[test]
fn a_pattern_that_takes_herald_at_some_refs_or_letter_cases_alone_leaves_it_unknown() {
    assert_eq!(
        verdict(&selected(&["nightworksio/herald@v0.1.0"]), herald(None)),
        Verdict::Unknown(
            "their list names it only in \"nightworksio/herald@v0.1.0\", which allow it at some refs or in some letter cases alone"
                .to_owned()
        )
    );
    for pattern in ["NightWorksIO/Herald@*", "nightworksio/herald"] {
        let judged = verdict(&selected(&[pattern]), herald(Some(PIN)));
        assert!(
            matches!(judged, Verdict::Unknown(_)),
            "{pattern}: {judged:?}"
        );
    }
    assert_eq!(
        verdict(&selected(&["", "  "]), herald(None)),
        Verdict::Refused("their list names it in no pattern".to_owned())
    );
    assert_eq!(
        verdict(&selected(&["*", "!nightworksio/*@v1"]), herald(None)),
        Verdict::Unknown(
            "their list blocks \"!nightworksio/*@v1\" at some refs or in some letter cases, which herald does not judge"
                .to_owned()
        )
    );
    let verified = answered(false, true, &[]);
    assert_eq!(
        verdict(&verified, herald(None)),
        Verdict::Unknown(
            "their list allows the actions of the Marketplace's verified creators, and whether nightworksio is one is not read"
                .to_owned()
        )
    );
}

#[test]
fn a_github_owned_action_is_allowed_where_github_s_own_are_and_refused_where_none_is() {
    let checkout = Run {
        action: "actions/checkout",
        reference: Some(PIN),
    };
    let owned = answered(true, false, &[]);
    assert_eq!(verdict(&owned, checkout), Verdict::Allowed);
    let script = Run {
        action: "GitHub/codeql-action",
        reference: None,
    };
    assert_eq!(verdict(&owned, script), Verdict::Allowed);
    assert_eq!(
        verdict(&selected(&["nightworksio/*"]), checkout),
        Verdict::Refused(
            "they allow no GitHub-owned action, and their list names it in no pattern".to_owned()
        )
    );
    assert_eq!(checkout.named(), format!("actions/checkout@{PIN}"));
    assert_eq!(herald(None).named(), "nightworksio/herald");
}

#[test]
fn every_verdict_is_said_allowed_ones_first_and_a_refusal_as_a_mistake() {
    let runs = [
        herald(None),
        Run {
            action: "actions/checkout",
            reference: Some(PIN),
        },
    ];
    let findings = said(
        "o/r",
        &runs,
        vec![Verdict::Allowed, Verdict::Refused("x".to_owned())],
    );
    assert_eq!(
        findings.notes,
        vec!["o/r's Actions settings allow nightworksio/herald.".to_owned()]
    );
    assert_eq!(
        findings.mistakes,
        vec![format!(
            "o/r's Actions settings refuse actions/checkout@{PIN}: x, so a workflow naming it fails at its start; allow it in the repository's or its organization's Actions settings, as with the pattern actions/checkout@*."
        )]
    );
    let unknown = said("o/r", &runs[..1], vec![Verdict::Unknown("y".to_owned())]);
    assert_eq!(
        unknown.notes,
        vec!["Whether o/r's Actions settings allow nightworksio/herald is unknown: y.".to_owned()]
    );
}
