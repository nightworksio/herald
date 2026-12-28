//! The database of the store a Worker keeps, served at `/store` to
//! a token `[store] tokens` holds, so the CLI reaches the store through the
//! Worker: each request one transaction of the statements herald keeps its
//! records with, run in the Worker's own database, and every reply
//! uncached (ADR-0119).

use herald_core::{bearer, media, status};
use herald_pages::HEADERS;

use super::replies::{Answered, headed, missing, refusal, replied};
use super::{Inbound, Serving};

/// The reply to `inbound` at the store endpoint, over the database this run
/// serves.
pub(super) async fn kept<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> Answered {
    let Some(served) = serving.served else {
        return missing("store");
    };
    let answered = if presented(serving, inbound) {
        match served.answer(inbound.body).await {
            Ok(body) => replied(status::OK, media::JSON, body),
            Err(unserved) => refusal(
                unserved.status(),
                format!("the store ran nothing: {unserved}"),
            ),
        }
    } else {
        unpresented()
    };
    headed(answered, &HEADERS)
}

/// Whether `inbound` presents a token `[store] tokens` holds, each token
/// held compared whatever the others are.
fn presented<S, C, G, V, H, P, K>(
    serving: &Serving<'_, S, C, G, V, H, P, K>,
    inbound: &Inbound<'_>,
) -> bool {
    let tokens = serving
        .config
        .store
        .fronted()
        .map_or(&[][..], |fronted| fronted.tokens);
    inbound
        .header("authorization")
        .and_then(bearer)
        .is_some_and(|token| tokens.iter().filter(|held| held.holds(token)).count() > 0)
}

/// The refusal of the store asked for with no token `[store] tokens` holds.
fn unpresented() -> Answered {
    let mut refused = refusal(
        status::UNAUTHORIZED,
        "the store was asked for with no token [store] tokens holds",
    );
    refused
        .reply
        .headers
        .push(("www-authenticate".to_owned(), "Bearer".to_owned()));
    refused
}
