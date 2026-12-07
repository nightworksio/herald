use super::*;

const ALERTS: &[herald_kinds::Entry] = &[herald_kinds::Entry::read(
    herald_kinds::JobPermission::VulnerabilityAlerts,
)];

const TELEMETRY: [&str; 14] = [
    "amplitude",
    "aptabase",
    "bugsnag",
    "countly",
    "datadog",
    "google-analytics",
    "libhoney",
    "mixpanel",
    "opentelemetry",
    "posthog",
    "rollbar",
    "segment",
    "sentry",
    "snowplow",
];

#[test]
fn the_committed_security_page_is_the_one_herald_generates() {
    assert_eq!(
        security(),
        include_str!("../../../../.docs/security.md"),
        "regenerate it: cargo run -p herald-compose --example security > .docs/security.md"
    );
}

#[test]
fn the_supply_chain_bans_every_telemetry_crate() {
    let deny = include_str!("../../../../deny.toml");
    let lock = include_str!("../../../../Cargo.lock");
    for name in TELEMETRY {
        let banned =
            format!("{{ crate = \"{name}\", reason = \"reports on the person running it\" }}");
        assert!(deny.contains(&banned), "{name} is not banned");
        assert!(
            !lock.contains(&format!("name = \"{name}\"")),
            "{name} is linked"
        );
    }
}

#[test]
fn the_supply_chain_allows_the_hippocratic_license_3_0_and_no_other_hippocratic_licence() {
    let deny = include_str!("../../../../deny.toml");
    let (_, licenses) = deny.split_once("\n[licenses]\n").unwrap();
    let (_, allow) = licenses.split_once("\nallow = [\n").unwrap();
    let (allow, _) = allow.split_once("\n]\n").unwrap();
    let hippocratic: Vec<&str> = allow
        .lines()
        .map(str::trim)
        .filter(|line| line.contains("Hippocratic"))
        .collect();
    assert_eq!(hippocratic, ["\"LicenseRef-Hippocratic-3.0\","]);
}

#[expect(
    clippy::disallowed_methods,
    reason = "the page's claims name tests in files across the workspace"
)]
#[test]
fn each_claim_is_held_by_the_test_it_names() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (claim, test, file) in SECRETS.iter().chain(NEVER) {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let python = std::path::Path::new(file)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("py"));
        let defined = if python {
            format!("def {test}(")
        } else {
            format!("fn {test}(")
        };
        assert!(text.contains(&defined), "{claim}: {test} is not in {file}");
    }
}

#[test]
fn each_kind_of_store_says_what_it_may_do_at_its_platform() {
    let page = security();
    let (_, stores) = page.split_once("\n## Stores\n").unwrap();
    let (stores, _) = stores.split_once("\n## Records\n").unwrap();
    for kind in crate::kinds().store_kinds() {
        assert!(stores.contains(&format!("\n### `{kind}`\n")), "{kind}");
    }
    for permission in ["Variables: write", "Contents: write", "`write:repository`"] {
        assert!(
            stores.contains(&format!("| {permission}")),
            "{permission}\n{stores}"
        );
    }
}

#[test]
fn a_permit_the_platform_documents_none_for_is_said_so_and_a_pipe_is_escaped() {
    let permit = Permit {
        feature: "enqueue | jump",
        platform_permission: &[UNDOCUMENTED],
        why: "no page names one",
        documented: &["https://example.test/a", "https://example.test/b"],
        when: herald_kinds::When::Set("merge_queue"),
        job: Job::Apart,
        calls: &[],
    };
    assert_eq!(
        row(&permit, false),
        "| enqueue \\| jump | not documented by the platform | `merge_queue` set | no page names one [1](https://example.test/a) [2](https://example.test/b) The platform documents none, so it may need a permission herald cannot name. |\n"
    );
    let bare = Permit {
        platform_permission: &[],
        documented: &[],
        feature: "post",
        ..permit
    };
    assert_eq!(
        row(&bare, false),
        "| post | none beyond the credential | `merge_queue` set | no page names one |\n"
    );
    let alerts = Permit {
        job: Job::Token(herald_kinds::Grant::Entries(ALERTS)),
        ..bare
    };
    assert_eq!(
        row(&alerts, true),
        "| post | none beyond the credential | `vulnerability-alerts: read` | `merge_queue` set | no page names one |\n"
    );
    assert_eq!(
        row(&bare, true),
        "| post | none beyond the credential | never the job's token | `merge_queue` set | no page names one |\n"
    );
}
