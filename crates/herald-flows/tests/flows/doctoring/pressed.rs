//! What a layer names of a route's buttons that act: a press is taken only
//! where the layer carries its destination's interactions, and a layer
//! taking a press that re-runs a job reads a write credential for it; a
//! source approving as the person names its App (ADR-0098); a route that
//! tells a press's step in a line its channel shows, or in none, is named
//! (ADR-0108).

use super::*;

fn acting() -> Config {
    loaded(
        r#"version = 1
[store]
kind = "sqlite"
[sources.gate]
kind = "github"
repository = "acme/widget"
[destinations.posted]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
team = "T0123456789"
[destinations.posted.interactions]
signing = { secret = "HERALD_SLACK_SIGNING" }
[destinations.socket]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
team = "T0123456789"
[destinations.socket.interactions]
via = "socket"
app = { secret = "HERALD_SLACK_APP" }
[[routes]]
id = "posted"
sources = ["gate"]
destination = "posted"
channel = "C0123456789"
template = "herald:pull-request"
act = ["review"]
[[routes]]
id = "socket"
sources = ["gate"]
destination = "socket"
channel = "C0123456789"
template = "herald:pull-request"
act = ["review"]
act_line = "none"
[[routes]]
id = "reruns"
sources = ["gate"]
destination = "posted"
channel = "C0123456789"
template = "herald:pull-request"
act = ["rerun", "review"]
act_line = "channel"
[[routes]]
id = "quiet"
sources = ["gate"]
destination = "posted"
channel = "C0123456789"
template = "herald:pull-request"
"#,
    )
}

fn pressing(layer: &Layer) -> Vec<(String, Option<Tier>, String)> {
    on(&acting(), layer, &Here::default())
        .gaps
        .into_iter()
        .filter(|gap| gap.feature == "the buttons that act")
        .map(|gap| (gap.key, gap.first_layer, gap.why))
        .collect()
}

#[test]
fn a_press_is_named_where_the_layer_carries_its_destination_s_interactions_neither_way() {
    assert_eq!(
        pressing(&actions()),
        [
            (
                "routes[0].act".to_owned(),
                Some(Tier::Serverless),
                "a press on posted reaches herald at its endpoint, which this layer has none of; run herald where it does".to_owned(),
            ),
            (
                "routes[1].act".to_owned(),
                Some(Tier::Serverless),
                "a press on socket reaches herald over a session herald holds open, which this layer has none of; run herald where it does".to_owned(),
            ),
            (
                "routes[2].act".to_owned(),
                Some(Tier::Serverless),
                "a press on posted reaches herald at its endpoint, which this layer has none of; run herald where it does".to_owned(),
            ),
        ]
    );
    assert_eq!(
        pressing(&fastly())
            .into_iter()
            .map(|(key, _, _)| key)
            .collect::<Vec<_>>(),
        ["routes[1].act"]
    );
    assert_eq!(pressing(&server()), []);
}

fn writing(layer: &Layer) -> Vec<String> {
    on(&acting(), layer, &Here::default())
        .notes
        .into_iter()
        .filter(|note| note.contains("re-runs a job on a press"))
        .collect()
}

#[test]
fn a_layer_taking_presses_that_re_run_a_job_says_it_reads_a_write_credential_for_them() {
    assert_eq!(
        writing(&server()),
        [
            "The route reruns re-runs a job on a press, so the server layer reads the write credential of the source reading the pull request at each Done press that passes its checks."
        ]
    );
    assert_eq!(writing(&actions()), Vec::<String>::new());
    let endpoint = Layer {
        sessions: false,
        ..server()
    };
    let sessions = Layer {
        endpoint: false,
        ..server()
    };
    assert_eq!(writing(&endpoint), writing(&server()));
    assert_eq!(writing(&sessions), writing(&server()));
}

#[test]
fn a_source_approving_as_the_person_names_its_app_what_its_token_reaches_and_how_long_it_lasts() {
    let approving = |api: &str| {
        loaded(&format!(
            r#"version = 1
[store]
kind = "sqlite"
[sources.gate]
kind = "github"
repository = "acme/widget"
{api}approve = "as-person"
approve_sign_in = {{ client_id = "Iv23liApproves", least = "maintain" }}
[sources.paged]
kind = "github"
repository = "acme/other"
"#
        ))
    };
    let notes = |config: &Config| {
        on(config, &server(), &Here::default())
            .notes
            .into_iter()
            .filter(|note| note.starts_with("Approve on the post"))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        notes(&approving("")),
        [
            "Approve on the post of a pull request the source gate reads approves it in the presser's name: they sign in at https://github.com through the GitHub App Iv23liApproves, which must hold pull_requests: write and metadata: read alone and have user token expiry turned on, and must hold maintain or above on the repository. Their token is held for that one call and never kept; herald holds no App secret to revoke it with, so it lasts until GitHub expires it, eight hours after the sign-in as GitHub documents, or they revoke it."
        ]
    );
    let enterprise = notes(&approving("api = \"https://ghes.example/api/v3\"\n"));
    assert!(
        enterprise[0].contains("sign in at https://ghes.example through"),
        "{enterprise:?}"
    );
    let gitlab = loaded(
        r#"version = 1
[store]
kind = "sqlite"
[sources.lab]
kind = "gitlab"
repository = "acme/widget"
api = "https://gitlab.example/api/v4"
approve = "as-person"
approve_sign_in = { client_id = "gitlab-approves" }
"#,
    );
    assert_eq!(
        notes(&gitlab),
        [
            "Approve on the post of a pull request the source lab reads approves it in the presser's name: they sign in at https://gitlab.example through the GitLab application gitlab-approves, which must have the device flow turned on and the api scope alone, and must hold write or above on the project, GitLab's Developer role being write. The api scope reaches everything they may do through GitLab's API, not only approving. Their token is held for that one call, never kept, and revoked at GitLab right after it; where the revocation fails it lasts until GitLab expires it or they revoke it."
        ]
    );
}

#[test]
fn a_route_telling_a_press_s_step_in_a_line_its_channel_shows_or_in_none_is_named() {
    let notes: Vec<String> = on(&acting(), &server(), &Here::default())
        .notes
        .into_iter()
        .filter(|note| note.contains("act_line"))
        .collect();
    assert_eq!(
        notes,
        [
            "The route socket posts no line telling a step a press takes (act_line = \"none\"), so only the presser learns what their press did.",
            "The route reruns tells each step a press takes in a line its channel shows (act_line = \"channel\"); act_line = \"thread\" keeps the line in the post's thread, and \"none\" posts none.",
        ]
    );
}

#[test]
fn a_source_approving_with_stored_tokens_names_how_they_are_handed_over_and_kept() {
    let stored = loaded(
        r#"version = 1
[store]
kind = "sqlite"
[sources.lab]
kind = "gitlab"
repository = "g/open"
approve = "as-person"
approve_token = { key = { secret = "HERALD_APPROVE_KEY" } }
"#,
    );
    let notes: Vec<String> = on(&stored, &server(), &Here::default())
        .notes
        .into_iter()
        .filter(|note| note.starts_with("Approve on the post"))
        .collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(
        notes[0].starts_with("Approve on the post of a pull request the source lab reads approves it in the presser's name: each person hands herald their own fine-grained personal access token")
            && notes[0].contains("sealed under the secret HERALD_APPROVE_KEY"),
        "{notes:?}"
    );
}
