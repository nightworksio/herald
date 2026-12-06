//! What a config needs a GitHub Actions job's `permissions:` to grant the
//! job's own token (ADR-0100).

use herald_config::{Granted, Grantee, Role, Ungranted, granted, load, needs, tables};
use herald_kinds::{Entry, Grant, JobPermission};

const HELD: &str = r#"version = 1
[sources.app]
kind = "github"
repository = "nightworksio/app"
token = { secret = "GITHUB_TOKEN" }
signals = ["release", "alert"]
write = { token = { secret = "GITHUB_TOKEN" } }
sign_in = { client_id = "Iv1.0" }

[sources.apped]
kind = "github"
repository = "nightworksio/app"
token = { secret = "GITHUB_TOKEN" }
app = "herald"
signals = ["alert"]

[sources.pat]
kind = "github"
repository = "nightworksio/app"
token = { secret = "PAT" }
signals = ["alert"]

[merge_queues.main]
source = "pat"
runs = "herald"
write = { token = { secret = "GITHUB_TOKEN" } }
"#;

const GRANTED: &str = r#"version = 1
[store]
kind = "git-branch"
key = { secret = "KEY" }

[sources.app]
kind = "github"
repository = "nightworksio/app"
token = { secret = "GITHUB_TOKEN" }
signals = ["release", "alert", "milestone"]

[sources.pat]
kind = "github"
repository = "nightworksio/app"
token = { secret = "PAT" }
signals = ["run"]
"#;

fn nothing(_: &str) -> Result<String, String> {
    Err("no file".to_owned())
}

fn by_job(found: &[herald_config::Needs], name: &str, feature: &str) -> bool {
    found
        .iter()
        .filter(|needs| needs.name == name)
        .flat_map(|needs| &needs.needs)
        .find(|need| need.permit.feature.starts_with(feature))
        .unwrap_or_else(|| panic!("{name} needs no `{feature}`"))
        .job
}

#[test]
fn the_job_s_own_token_makes_the_requests_of_each_credential_naming_github_token() {
    let read = tables("herald.toml", HELD, &nothing).unwrap();
    let found = needs(&read, &crate::common::kinds());
    assert!(by_job(&found, "app", "read the repository"));
    assert!(by_job(&found, "app", "read its Dependabot alerts"));
    assert!(by_job(&found, "app", "re-run a failed job"));
    assert!(!by_job(&found, "app", "sign an operator or a person in"));
    assert!(!by_job(&found, "apped", "read its Dependabot alerts"));
    assert!(!by_job(&found, "pat", "read its Dependabot alerts"));
    assert!(!by_job(&found, "pat", "list its pull requests"));
    assert!(by_job(&found, "pat", "merge a pull request"));
}

#[test]
fn a_config_s_entries_are_each_key_at_its_most_access_with_whatever_needs_it() {
    let kinds = crate::common::kinds();
    let config = load("herald.toml", GRANTED, &nothing, &kinds).unwrap();
    let found = needs(&tables("herald.toml", GRANTED, &nothing).unwrap(), &kinds);
    let app = || Grantee::Table(Role::Source, "app".to_owned());
    let Granted { entries, ungranted } = granted(&config, &found);
    assert_eq!(
        entries,
        [
            (
                Entry::write(JobPermission::Contents),
                vec![Grantee::Checkout, app(), Grantee::Store]
            ),
            (Entry::read(JobPermission::Issues), vec![app()]),
            (Entry::read(JobPermission::SecurityEvents), vec![app()]),
            (Entry::read(JobPermission::VulnerabilityAlerts), vec![app()]),
        ]
    );
    let said: Vec<(&str, bool)> = ungranted
        .iter()
        .map(
            |Ungranted {
                 holder,
                 feature,
                 grant,
             }| {
                assert_eq!(holder, &app());
                (*feature, matches!(grant, Grant::Cannot(_)))
            },
        )
        .collect();
    assert_eq!(
        said,
        [
            ("read the repository, each member's, and its tags", false),
            ("read its secret scanning alerts", true),
        ]
    );
    assert_eq!(app().to_string(), "source `app`");
    assert_eq!(
        Grantee::Table(Role::Destination, "chat".to_owned()).to_string(),
        "destination `chat`"
    );
    assert_eq!(Grantee::Checkout.to_string(), "the checkout of the config");
    assert_eq!(Grantee::Store.to_string(), "the store");
    assert_eq!(Grantee::Pages.to_string(), "`[federation.pages]`");
}

#[test]
fn a_static_log_committed_with_the_job_s_own_token_needs_contents_write() {
    let kinds = crate::common::kinds();
    let paged = |pages: &str| {
        let text = format!(
            "version = 1\n[store]\nkind = \"sqlite\"\n\n[federation]\ndomain = \"owner.example\"\nkeys = [{{ secret = \"HERALD_KEY\" }}]\n\n[federation.pages]\nurl = \"https://owner.example/log\"\n{pages}\n"
        );
        let config = load("herald.toml", &text, &nothing, &kinds).unwrap();
        let found = needs(&tables("herald.toml", &text, &nothing).unwrap(), &kinds);
        granted(&config, &found)
            .entries
            .into_iter()
            .filter(|(_, holders)| holders.contains(&Grantee::Pages))
            .map(|(entry, _)| entry)
            .collect::<Vec<_>>()
    };
    assert_eq!(paged(""), [Entry::write(JobPermission::Contents)]);
    assert_eq!(paged("token = { secret = \"PAGES_TOKEN\" }"), []);
    assert_eq!(paged("artifact = \"_site\""), []);
}
