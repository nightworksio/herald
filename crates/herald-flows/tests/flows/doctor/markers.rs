//! What doctor says a marker key derived from a destination's credential
//! costs where herald reads markers back (ADR-0011).

use super::*;

/// What a derived marker key costs the route `releases`, whose
/// destination reads back a step a run stopped in.
const RESUMED: &str = "a step a run stopped in before recording it is taken again on the route releases where a run after the rotation resumes it, as that run looks for the step by its marker";

/// Each note `doctor` gives of `config` on the store `store` about markers.
fn marked(config: &herald_config::Config, store: &'static str) -> Vec<String> {
    doctored(config, &layer(&[store]))
        .notes
        .into_iter()
        .filter(|note| note.starts_with("Each post's markers"))
        .collect()
}

#[test]
fn a_config_on_a_store_that_keeps_records_has_no_gaps_and_notes_a_derived_marker_key() {
    let branch = on("git-branch", "");
    let noted = doctor(
        &branch,
        &layer(&STORES),
        &[],
        &herald_flows::Here::default(),
    )
    .notes;
    assert!(noted[1].starts_with(LISTED), "{noted:?}");
    let findings = doctored(&branch, &layer(&STORES));
    assert_eq!(findings.gaps, []);
    assert_eq!(findings.notes.len(), 1);
    assert!(
        findings.notes[0].contains(&format!(
            "forgets every earlier marker, so {RESUMED}, and the route releases leaves its pin from before the rotation pinned"
        )),
        "{:?}",
        findings.notes
    );
    let mut twice = branch.clone();
    let mut again = twice.routes[0].clone();
    again.route.id = herald_core::RouteId::new("again");
    twice.routes.push(again);
    let both = &doctored(&twice, &layer(&STORES)).notes[0];
    assert!(both.contains("is taken again on the routes releases and again where a run after the rotation resumes it"), "{both}");
    assert!(both.contains("and the routes releases and again leave their pins from before the rotation pinned, as pin = \"markers\" finds those pins by their markers."), "{both}");
    let keyed = on(
        "git-branch",
        "[markers]\nkey = { secret = \"HERALD_MARKER_SECRET\" }\n",
    );
    assert_eq!(
        doctored(&keyed, &layer(&STORES)).notes,
        Vec::<String>::new()
    );
}

#[test]
fn a_derived_marker_key_costs_a_store_that_keeps_records_a_resumed_step_where_its_route_reads_posts_back()
 {
    let mut unpinned = on("git-branch", "");
    unpinned.routes[0].route.delivery.pin = None;
    assert_eq!(
        marked(&unpinned, "git-branch"),
        [format!(
            "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so {RESUMED}. Set [markers] key = {{ secret = \"HERALD_MARKER_SECRET\" }} to keep them."
        )]
    );
    let mut markers = on("markers", "");
    markers.routes[0].route.delivery.pin = None;
    assert_eq!(
        marked(&markers, "markers"),
        [
            "Each post's markers are keyed by its destination's credential, as no [markers] key is set. Rotating that credential forgets every earlier marker, so the markers store can post again an announcement made before the rotation. Set [markers] key = { secret = \"HERALD_MARKER_SECRET\" } to keep them."
        ]
    );
    let hooked = load(
        "herald.toml",
        "version = 1\n[store]\nkind = \"sqlite\"\n[destinations.hook]\nkind = \"slack\"\nwebhook = { secret = \"W\" }\n[sources.gate]\nkind = \"github\"\nrepository = \"o/r\"\n[[routes]]\nid = \"hooked\"\nsources = [\"gate\"]\ndestination = \"hook\"\ntemplate = \"t\"\n[templates.t]\ntitle = \"t\"\nbody = \"b\"\n",
        &|_| Err(String::new()),
        &crate::harness::kinds(),
    )
    .unwrap();
    assert_eq!(marked(&hooked, "sqlite"), Vec::<String>::new());
}
