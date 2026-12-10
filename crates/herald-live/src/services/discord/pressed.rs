//! Discord's check of an Interactions Endpoint URL and a Review press of a
//! made-up post, posted to `herald server` as Discord posts them and signed
//! by an application of the check's own whose public key the destination
//! names, each answered as Discord expects (ADR-0098).

use std::net::TcpListener;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use super::{
    Application, INTERACTIONS, Pressing, TOKEN, deferred, endpoint_checked, posting, snowflake,
};
use crate::check::{Failure, ensure};
use crate::env::{Env, Secret};
use crate::events::{self, DESTINATION, Stamp, marker};
use crate::herald::{Given, Herald, Place, Running};
use crate::hosts::{HEALTH, UP};
use crate::http::Api;
use crate::wait::{SETTLE, eventually};

/// The address herald server listens on, where the check reaches it.
const LOOPBACK: &str = "127.0.0.1";
/// What the custom id of a post's Review button starts with, before its
/// offer's id: 16 bytes in base64url, unpadded, as herald draws one.
const REVIEW: &str = "herald:review:";
/// The type of a server's text channel.
const TEXT_CHANNEL: u64 = 0;

/// What the check makes up on Discord's side, each id the snowflake of its
/// stamp and this.
#[derive(Clone, Copy)]
enum Made {
    Application = 1,
    Bot,
    Guild,
    Channel,
    Post,
    Presser,
    Offer,
    Press,
    Ping,
}

pub(super) fn answered(env: &Env) -> Result<(), Failure> {
    let herald = Herald::of(env)?;
    let stamp = Stamp::new();
    let id = |what| made(&stamp, what);
    let application = Application::new(id(Made::Application))?;
    let (guild, channel) = (id(Made::Guild), id(Made::Channel));
    let port = free_port()?;
    let place = Place::new(&config(
        (&stamp.word(), port),
        &application,
        (&guild, &channel),
    ))?;
    let token = Secret::made(TOKEN, id(Made::Bot));
    let key = marker(&stamp);
    let mut server = herald.start(
        &place,
        &["server"],
        &[Given::secret(&token), Given::secret(&key)],
    )?;
    let base = format!("http://{LOOPBACK}:{port}");
    up(&mut server, &base).map_err(|failure| shown(&failure, &server))?;
    let path = format!("{INTERACTIONS}{DESTINATION}");
    endpoint_checked(
        &application,
        &base,
        &path,
        snowflake(stamp.millis()) + Made::Ping as u64,
    )
    .map_err(|failure| shown(&failure, &server))?;
    let (message, presser) = (id(Made::Post), id(Made::Presser));
    let at = Pressing {
        guild: &guild,
        channel: (&channel, TEXT_CHANNEL),
        message: &message,
        user: &presser,
    };
    let custom = format!("{REVIEW}{}", offer(&stamp));
    let press = application.press(&at, &custom, &id(Made::Press));
    let answer = application.post(&base, &path, &press)?;
    let deferred = deferred();
    ensure(
        answer.status == 200 && answer.json().ok().as_ref() == Some(&deferred),
        || {
            format!(
                "herald server answered the press of {custom} with {} {}, not {deferred}",
                answer.status,
                answer.text()
            )
        },
    )
    .map_err(|failure| shown(&failure, &server))?;
    server.alive().map_err(|failure| shown(&failure, &server))
}

/// A config keeping records in SQLite, listening on the port, and posting
/// on the route to the made-up channel of the made-up server, its
/// interactions taken over HTTP and checked against `application`'s key.
fn config(
    (route, port): (&str, u16),
    application: &Application,
    (guild, channel): (&str, &str),
) -> String {
    let head = format!(
        "{}\n[server]\nlisten = \"{LOOPBACK}:{port}\"\n",
        events::records()
    );
    let interactions = format!(
        "interactions = {{ via = \"http\", application = \"{}\", key = \"{}\", guild = \"{guild}\" }}\n",
        application.id(),
        application.key()
    );
    events::config(
        &head,
        &posting(&interactions),
        route,
        &format!("channel = \"{channel}\"\n"),
    )
}

/// `failure`, with what `server` printed.
fn shown(failure: &Failure, server: &Running) -> Failure {
    Failure::new(format!(
        "{failure}\nherald server printed:\n{}",
        server.printed()
    ))
}

/// That herald server at `base` says it is up, while `server` runs.
fn up(server: &mut Running, base: &str) -> Result<(), Failure> {
    let api = Api::new(base)?;
    eventually(SETTLE, &format!("{UP} at {base}{HEALTH}"), || {
        server.alive()?;
        Ok(api
            .get(HEALTH, &[])
            .is_ok_and(|answer| answer.status == 200 && answer.text().contains(UP))
            .then_some(()))
    })
}

/// An offer's id the check makes up, as herald writes one.
fn offer(stamp: &Stamp) -> String {
    URL_SAFE_NO_PAD
        .encode((u128::from(snowflake(stamp.millis())) + Made::Offer as u128).to_be_bytes())
}

/// The id the check makes up as `what`.
fn made(stamp: &Stamp, what: Made) -> String {
    (snowflake(stamp.millis()) + what as u64).to_string()
}

/// A port on [`LOOPBACK`] nothing listens on.
fn free_port() -> Result<u16, Failure> {
    TcpListener::bind((LOOPBACK, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| Failure::new(format!("no free port was found on {LOOPBACK}: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_config_listens_on_the_loopback_and_names_the_key() {
        let application = Application::new("1500000000000000001".to_owned()).unwrap();
        let config = config(
            ("live1n0", 41234),
            &application,
            ("1500000000000000002", "1500000000000000003"),
        );
        assert!(config.contains("listen = \"127.0.0.1:41234\""));
        assert!(config.contains(&format!("key = \"{}\"", application.key())));
        assert!(config.contains("guild = \"1500000000000000002\""));
        assert!(config.contains("channel = \"1500000000000000003\""));
        assert!(config.contains("via = \"http\""));
    }

    #[test]
    fn a_made_offer_reads_as_herald_s() {
        let offer = offer(&Stamp::new());
        assert_eq!(offer.len(), 22);
        assert!(
            offer
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        );
    }

    #[test]
    fn each_made_id_differs() {
        let stamp = Stamp::new();
        assert_ne!(made(&stamp, Made::Post), made(&stamp, Made::Press));
        assert_ne!(made(&stamp, Made::Application), made(&stamp, Made::Bot));
    }
}
