//! What `doctor` says of a config whose every key a platform issues the
//! value of is left as a placeholder: each is named by its key, still to
//! fill, and no value standing in for one is told as the config's.

use super::world::*;

/// A config writing a placeholder at each key a platform issues the value
/// of, on every kind that names one.
const PLACEHOLDERS: &str = r#"version = 1
[store]
kind = "sqlite"
[server]
url = "https://herald.example"
[status]
serve = true
access = "sign-in"
[status.sign_in]
source = "gate"
client_id = "<the status App's client id>"
[github_apps.herald]
client_id = "<the herald App's client id>"
private_key = { secret = "HERALD_APP_KEY" }
[sources.gate]
kind = "github"
repository = "acme/widget"
app = "herald"
write = { token = { secret = "HERALD_RERUN" } }
sign_in = { client_id = "<the re-running App's client id>" }
approve = "as-person"
approve_sign_in = { client_id = "<the approving App's client id>" }
[sources.lab]
kind = "gitlab"
repository = "acme/widget"
api = "https://gitlab.example/api/v4"
approve = "as-person"
approve_sign_in = { client_id = "<the GitLab application's client id>" }
[destinations.agency]
kind = "discord"
token = { secret = "HERALD_DISCORD_TOKEN" }
[destinations.agency.interactions]
application = "<Discord application id>"
guild = "<agency Discord server id>"
key = "<Discord application public key, hex>"
[destinations.team]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
team = "<the workspace's id>"
enterprise = "<the organization's id>"
[destinations.teams]
kind = "teams"
app_id = "<the bot's app id>"
app_password = { secret = "HERALD_TEAMS_APP_PASSWORD" }
tenant = "<the bot's tenant>"
[destinations.matrix]
kind = "matrix"
homeserver = "https://matrix.example"
token = { secret = "HERALD_MATRIX_TOKEN" }
[destinations.mail]
kind = "email"
transport = "gmail"
service_account = "<service account address>"
private_key = { secret = "HERALD_GMAIL_KEY" }
user = "<the sending user's address>"
from = "<the sender's address>"
reply_to = "<the reply address>"
blind_copies = "separate"
[destinations.graph]
kind = "email"
transport = "graph"
tenant = "<the mail app's tenant>"
client_id = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9"
client_secret = { secret = "HERALD_GRAPH_SECRET" }
user = "<the Graph user's address>"
from = "<the Graph sender's address>"
[people.owner]
chat = { agency = "<owner's Discord user id>" }
[[routes]]
id = "news"
sources = ["gate"]
destination = "agency"
channel = "<agency channel id>"
viewers = ["<a viewing role's id>"]
subscribe = { role = "<the subscribers' role id>" }
template = "herald:release"
[[routes]]
id = "slacked"
sources = ["gate"]
destination = "team"
channel = "<the Slack channel's id>"
template = "herald:release"
[[routes]]
id = "carded"
sources = ["gate"]
destination = "teams"
conversation = "<the Teams conversation's id>"
template = "herald:release"
[[routes]]
id = "roomed"
sources = ["gate"]
destination = "matrix"
room = "<the Matrix room's id>"
template = "herald:release"
[[routes]]
id = "mailed"
sources = ["gate"]
destination = "mail"
to = ["<first owner's address>"]
cc = ["<second owner's address>"]
bcc = ["<third owner's address>"]
template = "herald:release"
"#;

#[test]
fn doctor_names_each_key_a_placeholder_holds_and_never_its_stand_in() {
    let setup = setup(PLACEHOLDERS);
    let path = setup.directory.path().join("herald.toml");
    let config = crate::loaded(&path.display().to_string(), PLACEHOLDERS, &setup.vars).unwrap();
    let placeholders = PLACEHOLDERS.matches("\"<").count();
    let stood: Vec<&str> = config
        .unfilled
        .iter()
        .filter_map(|value| value.stand_in.as_deref())
        .collect();
    assert_eq!(config.unfilled.len(), placeholders, "{:?}", config.unfilled);
    assert_eq!(stood.len(), placeholders, "{:?}", config.unfilled);
    for args in [
        &["doctor"][..],
        &["doctor", "--layer", "server"],
        &["doctor", "--layer", "server", "--format", "json"],
        &["doctor", "--online"],
    ] {
        let run = herald(&setup, &World::default(), args);
        let said = format!("{}{}", run.out, run.err);
        for stand_in in &stood {
            assert!(!said.contains(stand_in), "{args:?}: {stand_in}: {said}");
        }
        assert!(!said.contains("unset-"), "{args:?}: {said}");
    }
    let run = herald(&setup, &World::default(), &["doctor", "--layer", "server"]);
    assert!(
        run.out.contains(
            "through the GitHub App sources.gate.approve_sign_in.client_id, still to fill, which must hold"
        ),
        "{}",
        run.out
    );
    assert!(
        run.out.contains(
            "through the GitLab application sources.lab.approve_sign_in.client_id, still to fill, which must"
        ),
        "{}",
        run.out
    );
}
