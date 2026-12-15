//! What each session a destination holds comes to when doctor opens it
//! once (ADR-0016).

use std::time::Duration;

use lunarlight_clock::Timer;
use lunarlight_http::Http;
use lunarlight_socket::WebSockets;

use super::{Findings, gap};
use crate::Connected;
use crate::sessions::greeted;

/// Each session `connected`'s destinations hold, opened once through
/// `sockets` and left as soon as its platform takes it up, waiting at most
/// `within` by `timer`: a note for each taken up, and a gap for each not.
pub async fn opened_sessions<H: Http, So: WebSockets, Ti: Timer>(
    connected: &Connected<H>,
    sockets: &So,
    (timer, within): (&Ti, Duration),
) -> Findings {
    let mut findings = Findings::default();
    for (name, interacting, http, opening) in connected.interactions() {
        let Some(mut session) = interacting.session() else {
            continue;
        };
        let destination = name.as_str();
        match greeted(
            name,
            &mut *session,
            (http, opening),
            (sockets, timer, within),
        )
        .await
        {
            Ok(()) => findings.notes.push(format!(
                "The destination \"{destination}\" opens its session, and its platform takes it up."
            )),
            Err(why) => findings.gaps.push(gap(
                &format!("carrying commands over the session of the destination \"{destination}\""),
                format!("destinations.{destination}.interactions"),
                format!("{}: {why}", session.unreachable()),
            )),
        }
    }
    findings
}
