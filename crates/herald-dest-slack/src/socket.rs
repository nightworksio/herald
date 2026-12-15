//! Slack's Socket Mode as herald holds it: a connection opened with the
//! app-level token, each envelope acknowledged and each command it carries
//! handed over (ADR-0016). Nothing here does I/O.

use std::collections::BTreeMap;

use herald_core::itself::USER_AGENT;
use herald_core::{DestinationName, socket_under};
use herald_ports::{Answered as _, Asking as _};
use lunarlight_http::{Method, Request, Response};
use lunarlight_secret::{Secret, SecretText};
use serde_json::{Value, json};

use crate::interact::{Interacting, Received};
use crate::web_api::APPS_CONNECTIONS_OPEN;

/// What a driver does with one envelope Slack sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enveloped {
    /// The frame that acknowledges it, where it asks for one.
    pub acknowledgement: Option<String>,
    /// The command it carries, where it carries one.
    pub received: Option<Received>,
    /// How Slack ended the connection, where it did.
    pub ended: Option<Ended>,
    /// Whether Slack greeted the connection, ready to carry commands.
    pub greeted: bool,
}

/// How Slack ended a Socket Mode connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// To be opened again.
    Reconnect,
    /// For good, as Socket Mode was turned off for the app.
    Disabled,
}

/// The reason a disconnect gives where Socket Mode was turned off.
const LINK_DISABLED: &str = "link_disabled";

impl Interacting {
    /// The request that opens a Socket Mode connection with the app-level
    /// token `app`.
    #[must_use]
    pub fn opening(&self, app: &Secret<String>) -> Request {
        herald_ports::request(
            Method::Post,
            SecretText::plain(format!("{}/{}", self.api(), APPS_CONNECTIONS_OPEN.name())),
        )
        .header(
            "Content-Type",
            SecretText::plain("application/x-www-form-urlencoded"),
        )
        .identified(USER_AGENT)
        .bearing(app.clone())
    }

    /// What the envelope `frame`, carried to `destination`, asks of a driver.
    #[must_use]
    pub fn envelope(&self, destination: &DestinationName, frame: &str) -> Enveloped {
        let quiet = Enveloped {
            acknowledgement: None,
            received: None,
            ended: None,
            greeted: false,
        };
        let Ok(value) = serde_json::from_str::<Value>(frame) else {
            return quiet;
        };
        let kind = value.get("type").and_then(Value::as_str);
        match kind {
            Some("disconnect") => {
                let disabled = value.get("reason").and_then(Value::as_str) == Some(LINK_DISABLED);
                return Enveloped {
                    ended: Some(if disabled {
                        Ended::Disabled
                    } else {
                        Ended::Reconnect
                    }),
                    ..quiet
                };
            }
            Some("hello") => {
                return Enveloped {
                    greeted: true,
                    ..quiet
                };
            }
            _ => {}
        }
        let Some(id) = value.get("envelope_id").and_then(Value::as_str) else {
            return quiet;
        };
        let payload = value.get("payload").unwrap_or(&Value::Null);
        let read = match kind {
            Some("slash_commands") => {
                let fields: BTreeMap<String, String> = payload
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())))
                    .collect();
                self.command(destination, &fields).ok()
            }
            Some("interactive") => self.pressed(destination, payload).ok(),
            _ => None,
        };
        let (answer, received) = match read {
            Some(Received::Usage) => (serde_json::from_str::<Value>(&self.usage()).ok(), None),
            Some(Received::Ignored) | None => (None, None),
            Some(received) => (None, Some(received)),
        };
        let acknowledgement = match answer {
            Some(answer) => json!({ "envelope_id": id, "payload": answer }),
            None => json!({ "envelope_id": id }),
        };
        Enveloped {
            acknowledgement: Some(acknowledgement.to_string()),
            received,
            ended: None,
            greeted: false,
        }
    }
}

/// The address a `apps.connections.open` answer opens a connection at, on
/// a host under one of `domains`.
///
/// # Errors
///
/// What Slack said, where it opened none, or that the address lies outside
/// `domains`.
pub fn opened(response: &Response, domains: &[&str]) -> Result<String, String> {
    let body: Value = serde_json::from_slice(response.whole()).unwrap_or(Value::Null);
    let url = body
        .get("url")
        .and_then(Value::as_str)
        .filter(|url| url.starts_with("wss://"));
    match (body.get("ok").and_then(Value::as_bool), url) {
        (Some(true), Some(url)) if socket_under(url, domains) => Ok(url.to_owned()),
        (Some(true), Some(_)) => Err(format!(
            "Slack opened a Socket Mode connection on a host outside {}; add its domain to the destination's interactions domains to take it",
            domains.join(", ")
        )),
        _ => Err(format!(
            "Slack opened no Socket Mode connection: {}",
            body.get("error")
                .and_then(Value::as_str)
                .unwrap_or("it answered with no address")
        )),
    }
}

#[cfg(test)]
mod tests;
