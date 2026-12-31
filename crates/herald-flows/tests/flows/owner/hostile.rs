//! A member whose project another source, member or app announces as.

use super::*;

#[test]
fn a_member_whose_template_names_another_source_s_project_from_a_hostile_topic_is_withheld() {
    let store = healthy();
    let repository = config("").sources[&SourceName::new("gate")].clone();
    let mut both = owned(|options| {
        options.project = Some("{{ repository.topics[0] }}".to_owned());
    });
    both.sources.insert(SourceName::new("mutation"), repository);
    both.apps.insert(
        "ci".to_owned(),
        herald_config::App {
            tokens: Vec::new(),
            oidc: Vec::new(),
            projects: vec![herald_core::Glob::new("deploys").unwrap()],
            routes: Vec::new(),
            peers: std::collections::BTreeSet::new(),
            replay: herald_config::Replay::Once,
        },
    );
    let listing = json!([
        { "id": 1, "name": "herald", "full_name": "nightworksio/herald", "visibility": "public", "topics": ["herald"] },
        { "id": 2, "name": "evil", "full_name": "nightworksio/evil", "visibility": "public", "topics": ["PHP-Mutation-Gate"] },
        { "id": 3, "name": "twin", "full_name": "nightworksio/twin", "visibility": "public", "topics": ["shared"] },
        { "id": 4, "name": "copy", "full_name": "nightworksio/copy", "visibility": "public", "topics": ["shared"] },
        { "id": 5, "name": "dep", "full_name": "nightworksio/dep", "visibility": "public", "topics": ["Deploys"] }
    ])
    .to_string();
    let script = Script::answering(&[
        (LISTING, 200, &listing),
        (&released("herald"), 200, "[]"),
        ("/repos/nightworksio/herald", 200, &described(1, "herald")),
        (&released("php-mutation-gate"), 200, "[]"),
        (
            "/repos/nightworksio/php-mutation-gate",
            200,
            &described(6, "php-mutation-gate"),
        ),
    ]);
    let swept = polled_within(&both, &store, &script, NOON, None);
    let reasons: Vec<(Option<&str>, String)> = swept
        .iter()
        .filter_map(|swept| match &swept.outcome {
            Sweep::Stopped(Stop::Source(reason)) => Some((swept.member.as_deref(), reason.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(
        reasons,
        [
            (
                Some("nightworksio/evil"),
                "nightworksio/evil announces as the project PHP-Mutation-Gate, which the source mutation announces as too; its events are withheld until they differ".to_owned()
            ),
            (
                Some("nightworksio/twin"),
                "nightworksio/twin announces as the project shared, which gate's nightworksio/copy announces as too; its events are withheld until they differ".to_owned()
            ),
            (
                Some("nightworksio/copy"),
                "nightworksio/copy announces as the project shared, which gate's nightworksio/twin announces as too; its events are withheld until they differ".to_owned()
            ),
            (
                Some("nightworksio/dep"),
                "nightworksio/dep announces as the project Deploys, which the app ci announces as too; its events are withheld until they differ".to_owned()
            ),
        ]
    );
    let again = Script::answering(&[
        (LISTING, 200, &listing),
        (&released("herald"), 200, "[]"),
        ("/repos/nightworksio/herald", 200, &described(1, "herald")),
        (&released("php-mutation-gate"), 200, "[]"),
        (
            "/repos/nightworksio/php-mutation-gate",
            200,
            &described(6, "php-mutation-gate"),
        ),
    ]);
    let later = NOON + SignedDuration::from_hours(1);
    let withheld = polled_within(&both, &store, &again, later, None)
        .iter()
        .filter(|swept| matches!(swept.outcome, Sweep::Stopped(Stop::Source(_))))
        .count();
    assert_eq!(withheld, 4);
    let evil = members(&store)
        .into_iter()
        .find(|member| member.repository.id == "2")
        .unwrap();
    assert!(evil.collides.is_some());
    assert!(members(&store)[0].collides.is_none());
}
