//! A stored token whose source reads its end and its user: another user's
//! never stored, one GitLab no longer holds to its person approving
//! nothing, and each one's end told by doctor (ADR-0110).

use super::*;

#[test]
fn where_the_source_reads_a_token_s_end_a_token_of_another_user_is_never_stored() {
    let config = expiring();
    let store = held(&review_offer());
    let none = scripted(&[]);
    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let page = served(
        (&config, &store),
        &none,
        &page_request("GET", &path, &[], b""),
        (NOON, true),
    );
    let html = String::from_utf8(page.reply.body).unwrap();
    assert!(
        html.contains("the token of ada for the source open")
            && html.contains("Personal Access Token: Read")
            && !html.contains("User: Read"),
        "{html}"
    );
    let others = scripted(&[token_self(7)]);
    let refused = served(
        (&config, &store),
        &others,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-mallory"),
        (NOON, true),
    );
    assert_eq!(refused.reply.status, 422);
    let said = String::from_utf8(refused.reply.body).unwrap();
    assert!(said.contains("mallory&#39;s, not ada&#39;s"), "{said}");
    assert!(!said.contains("glpat-mallory"), "{said}");
    assert!(kept_token(&store).is_none());
    assert!(!others.seen().iter().any(|line| line.ends_with("/approve")));

    let handing = answered_with(&config, &store, &none, Stage::Pressed);
    let path = page_of(&handing.said);
    let own = scripted(&[token_self(42)]);
    let stored = served(
        (&config, &store),
        &own,
        &page_request("POST", &path, &[("origin", SERVER)], b"token=glpat-ada"),
        (NOON, true),
    );
    assert_eq!(stored.reply.status, 200, "{:?}", stored.refused);
    let record = kept_token(&store).unwrap();
    assert_eq!(record.owner, Some(42));
    assert_eq!(
        record.expires,
        Some("2027-06-30T00:00:00Z".parse::<Timestamp>().unwrap())
    );
    let opened = String::from_utf8(record.sealed_bytes().unwrap()).unwrap();
    assert!(opened.contains("|open|ada|42|glpat-ada"), "{opened}");
}

#[test]
fn where_the_source_reads_a_token_s_end_a_token_gitlab_no_longer_holds_to_its_person_approves_nothing()
 {
    let config = expiring();
    let opened = (MERGE_REQUEST, 200, merge_request("opened", HEAD, "author"));
    for (told, deleted, said) in [
        (token_self(7), true, "mallory"),
        (
            vec![(
                TOKEN_SELF,
                200,
                json!({ "name": "approve", "scopes": [], "active": false, "user_id": 42 })
                    .to_string(),
            )],
            true,
            "no longer works",
        ),
        (
            vec![(
                TOKEN_SELF,
                200,
                json!({ "name": "approve", "scopes": [], "active": true }).to_string(),
            )],
            true,
            "names no user",
        ),
        (vec![(TOKEN_SELF, 503, "{}".to_owned())], false, "503"),
    ] {
        let store = held(&review_offer());
        keep(&store, "glpat-approve", (None, Some(42)));
        let mut answers = vec![opened.clone()];
        answers.extend(told);
        let script = scripted(&[answers]);
        let refused = answered_with(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert!(!script.seen().iter().any(|line| line.ends_with("/approve")));
        assert_eq!(kept_token(&store).is_none(), deleted, "{said}");
        assert_eq!(kept(&store).pressed, None);
    }
}

#[test]
fn doctor_reads_each_stored_token_s_end_and_owner_where_its_source_reads_them() {
    let config = expiring();
    let doctored = |store: &Failing, script: &Script, takes: bool| {
        serving_with((&config, store), script, (NOON, takes), |serving| {
            pollster::block_on(herald_flows::approve_tokens_doctored(serving))
        })
    };
    let none = scripted(&[]);
    let empty = held(&review_offer());
    let found = doctored(&empty, &none, true);
    assert!(found.notes.is_empty() && found.mistakes.is_empty());

    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, Some(42)));
    let soon = scripted(&[vec![(
        TOKEN_SELF,
        200,
        json!({ "name": "approve", "scopes": [], "active": true, "expires_at": "2026-11-10", "user_id": 42 }).to_string(),
    )]]);
    let found = doctored(&store, &soon, true);
    assert_eq!(
        found.notes,
        ["ada's Approve token for open: it ends at 2026-11-10T00:00:00Z".to_owned()]
    );
    assert_eq!(doctored(&store, &none, false).notes.len(), 0);
    for (answer, said) in [
        (
            json!({ "name": "approve", "scopes": [], "active": false }).to_string(),
            "ada's Approve token for open: GitLab says it no longer works; they hand over a new one",
        ),
        (
            json!({ "name": "approve", "scopes": [], "active": true, "expires_at": "2026-01-01" })
                .to_string(),
            "ada's Approve token for open: it ended at 2026-01-01T00:00:00Z; they hand over a new one",
        ),
    ] {
        let script = scripted(&[vec![(TOKEN_SELF, 200, answer)]]);
        assert_eq!(doctored(&store, &script, true).mistakes, [said.to_owned()]);
    }
    let far = scripted(&[vec![(
        TOKEN_SELF,
        200,
        json!({ "name": "approve", "scopes": [], "active": true, "expires_at": "2027-12-01" })
            .to_string(),
    )]]);
    let found = doctored(&store, &far, true);
    assert!(found.notes.is_empty() && found.mistakes.is_empty());
    let unreachable = scripted(&[vec![(TOKEN_SELF, 503, "{}".to_owned())]]);
    assert_eq!(doctored(&store, &unreachable, true).mistakes.len(), 1);
    let mut unreadable = held(&review_offer());
    unreadable.fault = Fault::ReadsApproveTokens;
    assert_eq!(doctored(&unreadable, &none, true).mistakes.len(), 1);
    let unopened = held(&review_offer());
    keep_under(
        &unopened,
        ("another-key", "glpat-approve"),
        (None, Some(42)),
    );
    let found = doctored(&unopened, &none, true);
    assert_eq!(found.mistakes.len(), 1);
    assert!(found.mistakes[0].contains("does not open"));
    assert_eq!(none.seen().len(), 0);
    let paged_store = held(&review_offer());
    keep(&paged_store, "glpat-approve", (None, None));
    let found = serving_with((&paged(), &paged_store), &none, (NOON, true), |serving| {
        pollster::block_on(herald_flows::approve_tokens_doctored(serving))
    });
    assert!(found.notes.is_empty() && found.mistakes.is_empty());
}
