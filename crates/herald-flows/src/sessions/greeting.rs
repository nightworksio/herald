//! A session opened once and left as soon as its platform takes it up, as
//! `herald doctor --online` opens each (ADR-0016). It sends what taking it
//! up needs, such as Discord's identify, and takes up and acknowledges no
//! command.

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use herald_core::DestinationName;
use herald_kinds::{Connect, Effect, Session};
use herald_ports::{Answered as _, Answering as _};
use lunarlight_clock::Timer;
use lunarlight_http::{Http, HttpError, Response};
use lunarlight_socket::{Received, WebSocket as _, WebSockets};

/// Why a session's platform did not take it up, where it closed it first.
const CLOSED: &str = "the connection was closed before it was taken up";

/// Why a session's platform did not take it up, where it answered nothing
/// that does.
const UNTAKEN: &str = "it was answered, but not taken up";

/// What an opened session heard first: what its socket received, or
/// nothing in time.
enum Heard {
    Received(Result<Received, HttpError>),
    Late,
}

/// That `response` refused the session's credential.
pub(super) fn credential_refused(response: &Response) -> String {
    format!("the credential was refused, answering {}", response.status)
}

/// Whether `response` takes the session's credential, or that it refused
/// it.
fn credential_taken(response: &Response) -> Result<(), String> {
    if response.refuses_credential() {
        return Err(credential_refused(response));
    }
    Ok(())
}

/// Whether `effects` take the session up.
fn taken_up(effects: &[Effect]) -> Result<(), String> {
    if effects.contains(&Effect::Ready) {
        Ok(())
    } else {
        Err(UNTAKEN.to_owned())
    }
}

/// Whether `session` of `name` is taken up: connected as it connects, its
/// opening request sent through `opening` where it has one and else
/// through `http`, its socket opened through `sockets` and heard until its
/// platform takes it up, for at most `within` by `timer`. The socket is
/// dropped as soon as it is taken up.
///
/// # Errors
///
/// Why it was not taken up: its credential refused, no socket opened, the
/// platform closing it or stopping it, or nothing in time.
pub(crate) async fn greeted<H: Http, So: WebSockets, Ti: Timer>(
    name: &DestinationName,
    session: &mut (dyn Session + '_),
    (http, opening): (&H, Option<&H>),
    (sockets, timer, within): (&So, &Ti, Duration),
) -> Result<(), String> {
    let url = match session.connect() {
        Connect::Poll(request) => {
            let response = http
                .answer(request)
                .await
                .map_err(|error| error.to_string())?;
            credential_taken(&response)?;
            return taken_up(&session.polled(name, &response)?);
        }
        Connect::Socket(url) => url,
        Connect::Opening(request) => {
            let response = opening
                .unwrap_or(http)
                .answer(request)
                .await
                .map_err(|error| error.to_string())?;
            credential_taken(&response)?;
            session.opened(&response)?
        }
    };
    let mut socket = sockets
        .open(super::handshake(url))
        .await
        .map_err(|error| error.to_string())?;
    let mut late = pin!(timer.sleep(within));
    loop {
        let heard = {
            let mut receiving = pin!(socket.receive());
            poll_fn(|context| {
                if let Poll::Ready(received) = receiving.as_mut().poll(context) {
                    return Poll::Ready(Heard::Received(received));
                }
                if late.as_mut().poll(context).is_ready() {
                    return Poll::Ready(Heard::Late);
                }
                Poll::Pending
            })
            .await
        };
        let effects = match heard {
            Heard::Late => return Err(format!("it was not taken up within {within:?}")),
            Heard::Received(received) => match received.unwrap_or(Received::Closed(None)) {
                Received::Text(text) => session.heard(name, &text),
                Received::Closed(code) => {
                    let mut effects = session.closed(code);
                    effects.push(Effect::Reconnect);
                    effects
                }
                _ => continue,
            },
        };
        for effect in effects {
            match effect {
                Effect::Ready => return Ok(()),
                Effect::Stop(reason) => return Err(reason),
                Effect::Reconnect => return Err(CLOSED.to_owned()),
                Effect::Send(frame) => socket
                    .send(frame)
                    .await
                    .map_err(|error| error.to_string())?,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_taken_up_only_where_it_says_it_is_ready() {
        assert_eq!(
            taken_up(&[Effect::Beat(jiff::SignedDuration::ZERO), Effect::Ready]),
            Ok(())
        );
        assert_eq!(
            taken_up(&[Effect::Reconnect]),
            Err("it was answered, but not taken up".to_owned())
        );
    }
}
