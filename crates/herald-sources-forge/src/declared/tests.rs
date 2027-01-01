use herald_kinds::Permit;
use herald_testing::unwritten;
use herald_wire::github_app;
use lunarlight_oauth::vendors::forge::Instance;

use super::*;
use crate::Forge;

fn paths(permits: &'static [Permit]) -> impl Iterator<Item = &'static str> {
    permits
        .iter()
        .flat_map(|permit| permit.calls)
        .map(|call| call.path)
}

/// Whether `path` is the one Lunarlight asks a forge for a device's codes at.
fn device(path: &str) -> bool {
    [Forge::GitHub, Forge::GitLab]
        .into_iter()
        .filter_map(|forge| Instance::public(forge.into()).device_authorization_url())
        .any(|url| url.ends_with(path))
}

#[test]
fn every_path_each_forge_declares_but_a_registry_s_is_in_its_code_or_the_wire() {
    let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let src = manifest.join("src");
    let wire = manifest.join("../herald-wire/src");
    for permits in [github::PERMITS, gitlab::PERMITS, forgejo::PERMITS] {
        let forges = paths(permits).filter(|path| !path.starts_with("/v2/") && !device(path));
        assert_eq!(
            unwritten(forges, &[&src, &wire]).unwrap(),
            Vec::<String>::new()
        );
    }
}

#[test]
fn a_request_is_read_as_at_the_forge_s_default_api() {
    let get = |path: &str| ("GET", path.to_owned());
    assert_eq!(
        undeclared(
            Forge::GitHub,
            "https://ghe.example/api/v3",
            &[
                get("/api/v3/repos/o/r/releases"),
                ("POST", "/api/graphql".to_owned()),
                get("/api/v3/nothing")
            ]
        ),
        ["GET /nothing"]
    );
    assert_eq!(
        undeclared(
            Forge::GitHub,
            "https://api.github.com",
            &[get("/repos/o/r/tags"), get("/api/v3/repos/o/r/tags")]
        ),
        ["GET /api/v3/repos/o/r/tags"]
    );
    assert_eq!(
        undeclared(
            Forge::GitLab,
            "https://git.example/gitlab/api/v4/",
            &[
                get("/gitlab/api/v4/projects/o%2Fr/releases"),
                get("/gitlab/api/v4x/projects"),
                get("/oauth/token/info")
            ]
        ),
        ["GET /gitlab/api/v4x/projects"]
    );
    assert_eq!(
        undeclared(
            Forge::Forgejo,
            "https://code.example/api/v1",
            &[
                get("/api/v1/repos/o/r/pulls"),
                ("POST", "/api/graphql".to_owned())
            ]
        ),
        ["POST /api/graphql"]
    );
}

#[test]
fn a_view_or_a_merge_queue_reads_its_own_keys_and_the_source_s() {
    let read = |key: &str| match key {
        "view" | "merge_queue" | "view.release" => Some(herald_kinds::Setting::Table),
        "view.overviews" => Some(herald_kinds::Setting::List(vec!["capacity".to_owned()])),
        "merge_queue.runs" => Some(herald_kinds::Setting::Text("herald".to_owned())),
        _ => None,
    };
    for (when, held) in [
        (RELEASES, true),
        (TAGS, false),
        (CAPACITY, true),
        (ADVISORIES, false),
        (BASE, true),
        (HEADER, false),
        (FORGE_RUNS, false),
        (HERALD_RUNS, true),
        (OWNER_VIEW, false),
        (FILES, false),
    ] {
        assert_eq!(when.holds(&read), held, "{when}");
    }
}

#[test]
fn each_github_write_permit_names_what_herald_mints_its_token_with() {
    let named = |name: &str| match name {
        "contents" => "Contents",
        "pull_requests" => "Pull requests",
        "actions" => "Actions",
        other => panic!("{other} is named by no write permit"),
    };
    for (mint, minted, feature) in [
        (
            github_app::RERUN_PERMISSIONS,
            github_app::rerunning("r"),
            "re-run a failed job",
        ),
        (
            github_app::HAND_OFF_PERMISSIONS,
            github_app::handing_off("r"),
            "hand a pull request to GitHub's merge queue",
        ),
        (
            github_app::UPDATE_PERMISSIONS,
            github_app::updating("r"),
            "update a pull request's branch",
        ),
        (
            github_app::MERGE_PERMISSIONS,
            github_app::merging("r"),
            "merge a pull request, for herald's own queue",
        ),
    ] {
        assert_eq!(minted.permissions(), mint.permissions, "{feature}");
        let permit = github::PERMITS
            .iter()
            .find(|permit| permit.feature.starts_with(feature))
            .unwrap();
        let said = format!("{} {}", permit.platform_permission.join(" "), permit.why);
        assert!(said.contains(mint.titled), "{feature}: {}", mint.titled);
        for (name, level) in mint.permissions {
            let wanted = format!("{}: {level}", named(name));
            assert!(said.contains(&wanted), "{feature}: {wanted}");
        }
    }
}
