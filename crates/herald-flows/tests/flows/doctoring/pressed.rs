//! What a layer names of a route's buttons that act: a press is taken only
//! where the layer carries its destination's interactions (ADR-0098).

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
