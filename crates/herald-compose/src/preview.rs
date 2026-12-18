//! A previewed route's message as `herald preview` prints it and the
//! gallery shows it: as text, as the requests its destination sends, and
//! as JSON (ADR-0095 decision 2).

use herald_config::Config;
use herald_core::Announcement;
use herald_flows::{Against, Conversation, Previewed, Publisher, Served, Wire, enveloped, wired};
use herald_ports::{Asking as _, Opening};
use lunarlight_http::Request;
use serde_json::{Map, Value, json};

/// What a route that publishes each event as an envelope shows as text.
const ENVELOPES: &str =
    "it publishes each event as an envelope rather than a message; --format wire shows it";

/// Why a rendered message with no event shows no request.
const UNEVENTED: &str = "it renders no event";

/// What `shown` names: its route, its destination and what it rendered.
#[must_use]
pub fn head(shown: &Previewed) -> String {
    let to = format!("{} to {}", shown.route.as_str(), shown.destination.as_str());
    match &shown.against {
        None => to,
        Some(Against::Sample(kind, sample)) => format!("{to}, sample {kind} ({})", sample.name()),
        Some(Against::Report(name)) => format!("{to}, report {name} (sample view)"),
        Some(Against::Group(members)) => format!("{to}, samples as one group ({members})"),
    }
}

/// The line saying why the templates cannot render `shown`'s event.
fn unrendered(shown: &Previewed, reason: &str) -> String {
    format!(
        "{}: the templates cannot render this event: {reason}",
        head(shown)
    )
}

/// The lines of `shown` as its destination would show it, or of why its
/// templates cannot render the event; a route that publishes envelopes
/// says so.
#[must_use]
pub fn rendered(shown: &Previewed) -> Vec<String> {
    if shown.envelopes {
        return vec![format!("{}: {ENVELOPES}", head(shown))];
    }
    match &shown.rendered {
        Ok(announcement) => {
            let mut lines = vec![
                format!("{}:", head(shown)),
                format!("  title: {}", announcement.title.plain()),
            ];
            if let Some(thread) = &announcement.thread {
                lines.push(format!("  thread: {thread}"));
            }
            for (index, part) in announcement.parts.iter().enumerate() {
                lines.push(format!("  part {}:", index + 1));
                lines.extend(part.body().lines().map(|line| format!("    {line}")));
            }
            lines
        }
        Err(reason) => vec![unrendered(shown, reason)],
    }
}

/// What `shown`'s route sends or publishes, and what it rendered where it
/// renders through a template; or why its templates rendered nothing.
///
/// # Errors
///
/// Why `shown` shows no request: it renders no event, or its templates
/// cannot render it.
async fn wire_of<'a>(
    config: &Config,
    shown: &'a Previewed,
) -> Result<(Wire, Option<&'a Announcement>), &'a str> {
    let event = shown.event.as_ref().ok_or(UNEVENTED)?;
    if shown.envelopes {
        return Ok((enveloped(config, &shown.route, event), None));
    }
    let announcement = shown.rendered.as_ref().map_err(String::as_str)?;
    let wire = wired(config, &shown.route, (announcement, event)).await;
    Ok((wire, Some(announcement)))
}

/// What `served` says of the document it holds: who publishes it, and
/// what proves it, by name.
fn served_as(served: &Served) -> String {
    let proof = served.proof.named();
    match &served.by {
        Publisher::Actor(actor) => format!(
            "served, not sent: the actor {actor} publishes this document in its outbox and delivers it to each follower's inbox in a request signed by {proof}"
        ),
        Publisher::Feed => {
            format!("served, not sent: herald's feed lists this envelope, proved by {proof}")
        }
        Publisher::Peer(peer) => format!(
            "served, not sent: herald pushes this envelope to the peer {peer}'s inbox, proved by {proof}"
        ),
    }
}

/// How a conversation's connection opens, as preview shows it.
fn connected(conversation: &Conversation) -> String {
    let secured = match conversation.opening {
        Opening::Tls => "with TLS",
        Opening::StartTls => "to be upgraded to TLS",
        Opening::Plain => "plain",
    };
    format!("connect to {} {secured}:", conversation.to)
}

/// The lines of `shown` as the requests `wire` holds, each step named and
/// each request as it is sent, its secrets by name; or of the document it
/// serves; or of why it shows none.
fn printed_wire(shown: &Previewed, wire: &Wire) -> Vec<String> {
    let steps = match wire {
        Wire::Unsent(why) => return vec![format!("{}: {why}", head(shown))],
        Wire::Served(served) => {
            let mut lines = vec![
                format!("{}:", head(shown)),
                format!("  {}:", served_as(served)),
            ];
            let pretty = serde_json::to_string_pretty(&document(served)).unwrap_or_default();
            lines.extend(pretty.lines().map(|line| format!("    {line}")));
            return lines;
        }
        Wire::Sent(steps) => steps,
    };
    let mut lines = vec![format!("{}:", head(shown))];
    for stepped in steps {
        let named = crate::told::steps(std::slice::from_ref(&stepped.step));
        if stepped.requests.is_empty() && stepped.conversations.is_empty() {
            lines.push(format!("  {named}: no request"));
            continue;
        }
        lines.push(format!("  {named}:"));
        for request in &stepped.requests {
            lines.extend(request.shown().lines().map(|line| format!("    {line}")));
        }
        for conversation in &stepped.conversations {
            lines.push(format!("    {}", connected(conversation)));
            lines.extend(
                conversation
                    .lines
                    .iter()
                    .map(|line| format!("      {line}")),
            );
        }
    }
    lines
}

/// The lines of `shown` as `herald preview --format wire` prints it: the
/// requests it sends or the document it serves, or why it shows none; with
/// the value of each header of those requests, as [`headers_shown`] has it.
pub async fn wire_lines(config: &Config, shown: &Previewed) -> (Vec<String>, Vec<String>) {
    match wire_of(config, shown).await {
        Ok((wire, _)) => (printed_wire(shown, &wire), headers_shown(&wire)),
        Err(reason) => (vec![unrendered(shown, reason)], Vec::new()),
    }
}

/// The value of each header of the requests `wire` holds, as a dry run
/// shows it, each secret by its name: what a preview shows on purpose.
fn headers_shown(wire: &Wire) -> Vec<String> {
    let Wire::Sent(steps) = wire else {
        return Vec::new();
    };
    steps
        .iter()
        .flat_map(|stepped| &stepped.requests)
        .flat_map(|request| request.headers.iter().map(|(_, value)| value.to_string()))
        .collect()
}

/// `shown` as JSON: what it renders against, its text, and the requests its
/// first post sends; or why its templates cannot render the event; with
/// the value of each header of those requests, as [`headers_shown`] has
/// it.
pub async fn as_json(config: &Config, shown: &Previewed) -> (Value, Vec<String>) {
    let against = match &shown.against {
        None => Value::Null,
        Some(Against::Sample(kind, sample)) => {
            json!({ "kind": kind.as_str(), "sample": sample.name() })
        }
        Some(Against::Report(name)) => json!({ "report": name }),
        Some(Against::Group(members)) => json!({ "group": members }),
    };
    let mut fields = Map::new();
    fields.insert("route".to_owned(), json!(shown.route.as_str()));
    fields.insert("destination".to_owned(), json!(shown.destination.as_str()));
    fields.insert("against".to_owned(), against);
    let headers = match wire_of(config, shown).await {
        Ok((wire, announcement)) => {
            fields.extend(text_json(announcement, &wire));
            headers_shown(&wire)
        }
        Err(reason) => {
            fields.insert("error".to_owned(), json!(reason));
            Vec::new()
        }
    };
    (Value::Object(fields), headers)
}

/// The text of `announcement` and the requests `wire` holds, as JSON
/// fields.
fn text_json(announcement: Option<&Announcement>, wire: &Wire) -> Map<String, Value> {
    let (steps, unsent, served) = match wire {
        Wire::Sent(steps) => (
            steps
                .iter()
                .map(|stepped| {
                    json!({
                        "step": stepped.step,
                        "requests": stepped.requests.iter().map(request_json).collect::<Vec<_>>(),
                        "sessions": stepped.conversations.iter().map(|conversation| json!({
                            "to": conversation.to,
                            "opened": connected(conversation),
                            "lines": conversation.lines,
                        })).collect::<Vec<_>>(),
                    })
                })
                .collect::<Vec<_>>(),
            Value::Null,
            Value::Null,
        ),
        Wire::Served(served) => (Vec::new(), Value::Null, served_json(served)),
        Wire::Unsent(why) => (Vec::new(), json!(why), Value::Null),
    };
    let parts: Option<Vec<&str>> = announcement.map(|announcement| {
        announcement
            .parts
            .iter()
            .map(herald_core::Text::body)
            .collect()
    });
    Map::from_iter([
        (
            "title".to_owned(),
            json!(announcement.map(|announcement| announcement.title.plain())),
        ),
        (
            "thread".to_owned(),
            json!(announcement.and_then(|announcement| announcement.thread.as_ref())),
        ),
        ("parts".to_owned(), json!(parts)),
        ("steps".to_owned(), json!(steps)),
        ("unsent".to_owned(), unsent),
        ("served".to_owned(), served),
    ])
}

/// `served` as JSON: who publishes it, its name, what proves it, by name,
/// and the document.
fn served_json(served: &Served) -> Value {
    let (by, name) = match &served.by {
        Publisher::Actor(actor) => ("actor", Some(actor.as_str())),
        Publisher::Feed => ("feed", None),
        Publisher::Peer(peer) => ("peer", Some(peer.as_str())),
    };
    json!({
        "by": by,
        "name": name,
        "proof": served.proof.named(),
        "document": document(served),
    })
}

/// The document `served` holds, as the JSON it is.
fn document(served: &Served) -> Value {
    serde_json::from_str(&served.document).unwrap_or_default()
}

/// `request` as JSON, its secrets by name: its body as the JSON it holds,
/// as a dry run shows it where it holds none.
#[must_use]
pub fn request_json(request: &Request) -> Value {
    let body = request.shown_body().map_or(Value::Null, |shown| {
        serde_json::from_str(&shown).unwrap_or_else(|_| json!(shown))
    });
    json!({
        "method": request.method.as_str(),
        "url": request.url.redacted(),
        "headers": request
            .headers
            .iter()
            .map(|(name, value)| json!([name, value.redacted()]))
            .collect::<Vec<_>>(),
        "body": body,
    })
}

#[cfg(test)]
mod tests;
