//! `herald preview --destination`: every sample of each kind on a
//! destination of a kind reached the way it is first set up, each with the
//! template herald ships for that kind, reading no config, no secret and no
//! connection (ADR-0095 decision 3).

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::world::*;
use crate::*;

/// What `herald preview` printed as `args` ask, its config a file that does
/// not exist, with no environment and ports that fail the test when
/// called: its code, standard output and standard error.
fn destined(args: &[&str]) -> (u8, String, String) {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("herald.toml").display().to_string();
    let mut all = vec!["herald", "--config", &config, "preview"];
    all.extend(args);
    let all: Vec<String> = all.into_iter().map(ToOwned::to_owned).collect();
    let refused = |_: herald_ports::Base<'_>,
                   _: &herald_ports::Outbound|
     -> Result<Connection, String> { panic!("preview opened a connection") };
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = on_tokio(crate::run(
        &all,
        &BTreeMap::new(),
        &Connector::new(&refused, &|_, _| panic!("preview waited on a connection")),
        &mut out,
        &mut err,
    ));
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn preview_renders_each_kind_s_shipped_template_through_every_destination_kind_s_own_format() {
    let kinds = herald_compose::kinds().previewed();
    assert_eq!(
        kinds,
        [
            "discord",
            "mastodon",
            "matrix",
            "slack",
            "teams",
            "email",
            "activitypub"
        ]
    );
    let announced: BTreeSet<String> = herald_core::KindSpecs::default()
        .iter()
        .map(|spec| spec.kind.as_str().to_owned())
        .collect();
    for kind in kinds {
        for format in ["text", "wire"] {
            let asked = [
                "--destination",
                kind,
                "--sample",
                "plain",
                "--format",
                format,
            ];
            let (code, out, err) = destined(&asked);
            assert_eq!((code, err.as_str()), (DONE, ""), "{kind} {format}: {out}");
            assert!(!out.is_empty(), "{kind} {format}");
        }
        let (code, out, err) = destined(&["--destination", kind, "--format", "json"]);
        assert_eq!((code, err.as_str()), (DONE, ""), "{kind}: {out}");
        let shown: Vec<Value> = serde_json::from_str(&out).unwrap();
        let routes: BTreeSet<String> = shown
            .iter()
            .map(|one| one["route"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(routes, announced, "{kind}");
        for one in &shown {
            assert_eq!(one["destination"], kind, "{kind}: {one}");
            assert!(one.get("error").is_none(), "{kind}: {one}");
            assert!(one["unsent"].is_null(), "{kind}: {one}");
            assert!(
                one["title"].as_str().is_some_and(|title| !title.is_empty()),
                "{kind}: {one}"
            );
            let sent = one["steps"]
                .as_array()
                .is_some_and(|steps| !steps.is_empty());
            assert!(sent || one["served"].is_object(), "{kind}: {one}");
        }
    }
}

#[test]
fn preview_names_the_destination_kinds_it_renders_where_destination_names_none() {
    for given in ["herald", "herald-push", "carrier-pigeon"] {
        let (code, out, err) = destined(&["--destination", given]);
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (
                MISTAKEN,
                "",
                "--destination names no destination kind that renders a template; the kinds are discord, mastodon, matrix, slack, teams, email, activitypub\n"
            )
        );
    }
    for conflicting in [["--route", "release"], ["--event", "-"]] {
        let mut asked = vec!["--destination", "discord"];
        asked.extend(conflicting);
        let (code, out, err) = destined(&asked);
        assert_eq!((code, out.as_str()), (MISTAKEN, ""), "{conflicting:?}");
        assert!(
            err.contains("cannot be used with"),
            "{conflicting:?}: {err}"
        );
    }
}
