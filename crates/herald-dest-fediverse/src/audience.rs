//! Who may read a Mastodon route's followers-only statuses, asked right
//! before a run's first advisories section is sent there: only an account
//! that approves each follower is private (ADR-0067).

use std::fmt::Display;

use herald_kinds::{Audience, UNADVISED};
use herald_ports::Answering as _;
use lunarlight_http::Http;

use crate::mastodon::Mastodon;
use crate::options::Visibility;
use crate::target::placed;

/// What herald asks before a run's first advisory send, as doctor names
/// it.
pub const ASKS: &str = "the server's verify_credentials whether the account approves each follower (locked), through its token";

/// The requests the check takes.
pub(crate) const REQUESTS: usize = 1;

/// A server that could not be asked, for the reason `why`.
fn unasked(why: impl Display) -> Audience {
    Audience::Unread(format!(
        "the server could not be asked whether the account approves its followers: {why}"
    ))
}

/// Who may read the statuses `mastodon`'s route posts, asked through
/// `http`.
pub(crate) async fn audience<H: Http + ?Sized>(mastodon: &Mastodon, http: &H) -> Audience {
    if mastodon.route.visibility != Visibility::Private {
        return Audience::Public(UNADVISED.to_owned());
    }
    let asked = placed(mastodon).and_then(|target| Ok((target.whoami()?, target)));
    let (request, target) = match asked {
        Ok(asked) => asked,
        Err(untaken) => return unasked(untaken),
    };
    let answer = match http.answer(request).await {
        Ok(answer) if answer.succeeded() => answer,
        Ok(answer) => {
            return Audience::Unread(format!(
                "the server would not say whether the account approves its followers, as it answered {}",
                answer.status
            ));
        }
        Err(error) => return unasked(error),
    };
    let account = target.read_whoami(&answer).ok();
    match account.and_then(|account| account.locked()) {
        Some(true) => Audience::Private,
        Some(false) => Audience::Public(
            "the account takes followers without approval, so anyone may follow it and read its followers-only statuses; lock the account".to_owned(),
        ),
        None => Audience::Unread(
            "the server did not say whether the account approves its followers".to_owned(),
        ),
    }
}
