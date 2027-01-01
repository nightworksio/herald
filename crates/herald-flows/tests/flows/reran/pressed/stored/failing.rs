//! A stored-token press, hand-over or page post that cannot go on: a
//! token GitLab names another user for, a capability that cannot be drawn
//! or kept, a source that is not reached, a token that does not open, an
//! offer that moved, and a store that fails (ADR-0110).

use super::*;

#[test]
fn where_the_source_reads_a_token_s_user_one_of_another_user_approves_nothing() {
    let config = paged();
    for (told, deleted, said) in [
        (user_is(7, "mallory"), true, "mallory"),
        ((USER, 503, "{}".to_owned()), false, "503"),
    ] {
        let store = held(&review_offer());
        keep(&store, "glpat-approve", (None, Some(42)));
        let script = scripted(&[vec![opened_at(HEAD), told]]);
        let refused = answered_with(&config, &store, &script, Stage::Confirmed);
        assert!(refused.said.contains(said), "{said}: {}", refused.said);
        assert!(!script.seen().iter().any(|line| line.ends_with("/approve")));
        assert_eq!(kept_token(&store).is_none(), deleted, "{said}");
        assert_eq!(kept(&store).pressed, None);
    }
    let mut undeletable = held(&review_offer());
    keep(&undeletable, "glpat-approve", (None, Some(42)));
    undeletable.fault = Fault::WritesApproveTokens;
    let script = scripted(&[vec![opened_at(HEAD), user_is(7, "mallory")]]);
    let unavailable = answered_with(&config, &undeletable, &script, Stage::Confirmed);
    assert!(unavailable.trouble.is_some());
    assert!(kept_token(&undeletable).is_some());
}

#[test]
fn a_hand_over_whose_capability_cannot_be_drawn_or_kept_gives_no_page() {
    let config = paged();
    let none = scripted(&[]);
    let store = held(&review_offer());
    let drawless = answered_by(
        (&config, &store),
        &none,
        (&review(Stage::Pressed), NOON),
        (
            Some(keyed()),
            &crate::serving::Signing(false, crate::serving::Broken::Random),
        ),
    );
    assert!(drawless.trouble.is_some());
    assert!(!drawless.said.contains(SERVER), "{}", drawless.said);
    assert!(kept(&store).handing.is_empty());
    let mut unwritable = held(&review_offer());
    unwritable.fault = Fault::WritesActions;
    let unwritten = answered_with(&config, &unwritable, &none, Stage::Pressed);
    assert!(unwritten.trouble.is_some());
    assert!(!unwritten.said.contains(SERVER), "{}", unwritten.said);
    assert!(kept(&unwritable).handing.is_empty());
}

/// `text` with its source named `other`.
fn renamed(text: &str) -> Config {
    loaded(
        &text
            .replace("[sources.open]", "[sources.other]")
            .replace("sources = [\"open\"]", "sources = [\"other\"]"),
    )
}

#[test]
fn a_confirm_press_whose_source_is_unreached_whose_token_does_not_open_or_whose_offer_moved_approves_nothing()
 {
    let config = paged();
    let none = scripted(&[]);
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, None));
    let unreached = answered_over(
        ((&renamed(&paged_text()), &config), &store),
        &none,
        (&review(Stage::Confirmed), NOON),
        (Some(keyed()), &FakeMacs),
    );
    assert!(
        unreached.said.contains("no forge source of this config"),
        "{}",
        unreached.said
    );
    assert_eq!(none.seen().len(), 0);

    let store = held(&review_offer());
    keep_under(&store, ("another-key", "glpat-approve"), (None, None));
    let read = scripted(&[vec![opened_at(HEAD)]]);
    let unopened = answered_with(&config, &store, &read, Stage::Confirmed);
    assert!(unopened.trouble.is_some());
    assert_eq!(read.seen(), [format!("GET {MERGE_REQUEST}")]);

    let mut moved = held(&review_offer());
    keep(&moved, "glpat-approve", (None, Some(42)));
    moved.fault = Fault::ActionsConflict;
    let script = scripted(&[vec![opened_at(HEAD), user_is(42, "ada")]]);
    let in_hand = answered_with(&config, &moved, &script, Stage::Confirmed);
    assert!(in_hand.said.contains("in hand"), "{}", in_hand.said);
    assert!(answered_as(&moved, PressAnswer::InHand));
    assert!(!script.seen().iter().any(|line| line.ends_with("/approve")));
}

#[test]
fn a_hand_over_post_stores_nothing_where_the_offer_moved_the_person_or_source_is_gone_or_the_store_fails()
 {
    let config = paged();
    let none = scripted(&[]);
    let posted = |(prepared, serving): (&Config, &Config), store: &Failing, path: &str| {
        served_over(
            ((prepared, serving), store),
            &none,
            &page_request("POST", path, &[("origin", SERVER)], b"token=glpat-approve"),
            (NOON, true),
        )
    };
    for (fault, status) in [(Fault::ActionsConflict, 404), (Fault::WritesActions, 500)] {
        let mut store = held(&review_offer());
        let path = page_of(&answered_with(&config, &store, &none, Stage::Pressed).said);
        store.fault = fault;
        let answered = posted((&config, &config), &store, &path);
        assert_eq!(answered.reply.status, status);
        assert!(kept_token(&store).is_none());
    }
    let stranger =
        loaded(&paged_text().replace(&format!("team = \"{ADA}\""), "team = \"U0NOBODY00\""));
    let unsigned = loaded(
        &paged_text()
            .replace("approve = \"as-person\"\n", "")
            .replace(
                &format!("approve_token = {{ key = {{ secret = \"{KEY}\" }} }}\n"),
                "",
            ),
    );
    let loginless =
        loaded(&paged_text().replace("\"gitlab.com\" = \"ada\"", "\"codeberg.org\" = \"ada\""));
    let elsewhere = renamed(&paged_text());
    for ((prepared, serving), said) in [
        ((&stranger, &stranger), "no longer names you"),
        ((&unsigned, &unsigned), "approves with no stored token"),
        ((&loginless, &loginless), "names no login on gitlab.com"),
        (
            (&elsewhere, &config),
            "kept no token: the post&#39;s source is gone",
        ),
    ] {
        let store = held(&review_offer());
        let path = page_of(&answered_with(&config, &store, &none, Stage::Pressed).said);
        let answered = posted((prepared, serving), &store, &path);
        assert_eq!(answered.reply.status, 422, "{said}");
        let html = String::from_utf8(answered.reply.body).unwrap();
        assert!(html.contains(said), "{said}: {html}");
        assert!(kept_token(&store).is_none());
    }
}

/// What the operator's command does for ada over `store` under `config`,
/// its connections prepared from `prepared` and answered by `script`.
fn by_operator_over(
    (prepared, config): (&Config, &Config),
    (store, script): (&Failing, &Script),
    token: Option<&lunarlight_secret::Secret<String>>,
) -> Result<herald_flows::Handed, String> {
    serving_over(
        ((prepared, config), store),
        script,
        (NOON, true),
        |serving| {
            pollster::block_on(herald_flows::approve_token_by_operator(
                serving,
                (&SourceName::new("open"), "ada"),
                token,
            ))
        },
    )
}

#[test]
fn the_operator_is_told_why_a_token_cannot_be_stored_or_deleted() {
    let token = lunarlight_secret::Secret::named("the token", "approve-value");
    let unbound = unbound();
    let none = scripted(&[]);
    let mut unreadable = held(&review_offer());
    unreadable.fault = Fault::ReadsApproveTokens;
    let mut unwritable = held(&review_offer());
    unwritable.fault = Fault::WritesApproveTokens;
    let store = held(&review_offer());
    let unsealing = tokened("{ key = { secret = \"BAD\" }, whose = false }", true);
    let expiring = tokened(
        &format!("{{ key = {{ secret = \"{KEY}\" }}, expiry = true, whose = false }}"),
        true,
    );
    let unnamed = scripted(&[vec![
        (
            TOKEN_SELF,
            200,
            json!({ "name": "approve", "scopes": [], "active": true, "user_id": 42 }).to_string(),
        ),
        (USER_42, 503, "{}".to_owned()),
    ]]);
    for ((prepared, config), (store, script), token, said) in [
        (
            (&unbound, &unbound),
            (&unreadable, &none),
            Some(&token),
            "the stored token could not be read",
        ),
        (
            (&unbound, &unbound),
            (&unwritable, &none),
            None,
            "the token could not be deleted",
        ),
        (
            (&renamed(&paged_text()), &unbound),
            (&store, &none),
            Some(&token),
            "this run reaches no such source",
        ),
        (
            (&unsealing, &unsealing),
            (&store, &none),
            Some(&token),
            "the token could not be sealed",
        ),
        (
            (&expiring, &expiring),
            (&store, &unnamed),
            Some(&token),
            "503",
        ),
    ] {
        let refused = by_operator_over((prepared, config), (store, script), token).unwrap_err();
        assert!(refused.contains(said), "{said}");
    }
    assert!(kept_token(&store).is_none());
}

#[test]
fn a_confirm_press_whose_merge_request_cannot_be_read_approves_nothing() {
    let config = paged();
    let store = held(&review_offer());
    keep(&store, "glpat-approve", (None, Some(42)));
    let script = scripted(&[vec![(MERGE_REQUEST, 503, "{}".to_owned())]]);
    let refused = answered_with(&config, &store, &script, Stage::Confirmed);
    assert!(refused.said.contains("503"), "{}", refused.said);
    assert_eq!(script.seen(), [format!("GET {MERGE_REQUEST}")]);
    assert_eq!(kept(&store).pressed, None);
}
