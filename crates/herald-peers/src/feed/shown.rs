//! What a page shows of an envelope a feed lists: a public event's
//! identity, project, title, time, link and body, and nothing of a
//! tombstone or an event not public (ADR-0141).

use herald_core::{RELEASE_LINK, Visibility, web_url};
use jiff::Timestamp;
use serde_json::Value;

use super::{EVENT, TYPE};

/// A public event, as its envelope carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// Its identity.
    pub identity: String,
    /// Its project.
    pub project: String,
    /// Its title.
    pub title: String,
    /// When it happened.
    pub occurred: Timestamp,
    /// Its release link, else its first link, where it is a web address.
    pub link: Option<String>,
    /// Its body, as Markdown.
    pub body: String,
}

/// The public event `envelope` carries, where it carries one whole.
#[must_use]
pub fn shown(envelope: &Value) -> Option<Shown> {
    let text = |key: &str| envelope.get(key).and_then(Value::as_str);
    if text(TYPE) != Some(EVENT) || text("visibility") != Some(Visibility::Public.name()) {
        return None;
    }
    let links = envelope.get("links").and_then(Value::as_object);
    let link = links
        .and_then(|links| links.get(RELEASE_LINK).or_else(|| links.values().next()))
        .and_then(Value::as_str)
        .filter(|link| web_url(link))
        .map(str::to_owned);
    Some(Shown {
        identity: text("identity")?.to_owned(),
        project: text("project")?.to_owned(),
        title: text("title")?.to_owned(),
        occurred: text("occurred")?.parse().ok()?,
        link,
        body: text("body").unwrap_or_default().to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn envelope() -> Value {
        json!({
            "type": EVENT,
            "visibility": "public",
            "identity": "github.com/1/v1.2.0",
            "project": "nightworksio/herald",
            "title": "herald 1.2.0",
            "occurred": "2026-12-10T12:00:00Z",
            "body": "## Added\n\n- the page",
            "links": { "compare": "https://github.com/c", "release": "https://github.com/r" },
        })
    }

    #[test]
    fn a_public_event_shows_its_release_link_first() {
        let shown = shown(&envelope()).unwrap();
        assert_eq!(shown.identity, "github.com/1/v1.2.0");
        assert_eq!(shown.project, "nightworksio/herald");
        assert_eq!(shown.title, "herald 1.2.0");
        assert_eq!(shown.occurred.to_string(), "2026-12-10T12:00:00Z");
        assert_eq!(shown.link.as_deref(), Some("https://github.com/r"));
        assert_eq!(shown.body, "## Added\n\n- the page");
    }

    #[test]
    fn a_link_that_is_no_web_address_is_not_shown_and_the_first_stands_in() {
        let mut first = envelope();
        first["links"] = json!({ "a": "https://a.example/", "b": "https://b.example/" });
        assert_eq!(
            shown(&first).unwrap().link.as_deref(),
            Some("https://a.example/")
        );
        let mut scripted = envelope();
        scripted["links"] = json!({ "release": "javascript:alert(1)" });
        assert_eq!(shown(&scripted).unwrap().link, None);
        let mut bodiless = envelope();
        bodiless.as_object_mut().unwrap().remove("body");
        bodiless.as_object_mut().unwrap().remove("links");
        let bodiless = shown(&bodiless).unwrap();
        assert_eq!((bodiless.body.as_str(), bodiless.link), ("", None));
    }

    #[test]
    fn a_tombstone_an_event_not_public_or_one_missing_a_field_shows_nothing() {
        let mut tombstone = envelope();
        tombstone["type"] = json!("herald:Tombstone");
        let mut private = envelope();
        private["visibility"] = json!("private");
        let mut internal = envelope();
        internal["visibility"] = json!("internal");
        let mut unseen = envelope();
        unseen.as_object_mut().unwrap().remove("visibility");
        let mut untimed = envelope();
        untimed["occurred"] = json!("yesterday");
        let mut untitled = envelope();
        untitled.as_object_mut().unwrap().remove("title");
        for unshown in [tombstone, private, internal, unseen, untimed, untitled] {
            assert_eq!(shown(&unshown), None, "{unshown}");
        }
    }
}
