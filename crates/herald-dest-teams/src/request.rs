use std::sync::Arc;

use herald_chat::{Cuts, Untaken, limits};
use herald_core::itself::USER_AGENT;
use herald_core::{Announcement, Declined, Profile, Step};
use lunarlight_chat::{Target, Thread};
use lunarlight_http::Request;
use lunarlight_secret::Secret;

use crate::card::{self, Offers};
use crate::teams::MESSAGE;

/// What a Workflows webhook is, as a refusal names it.
const WEBHOOK: &str = "A Microsoft Teams Workflows webhook";

/// The content type of each request's JSON body.
pub(crate) const JSON: &str = "application/json; charset=utf-8";

const fn cannot(what: &'static str) -> Declined {
    Declined::Cannot {
        platform: WEBHOOK,
        what,
    }
}

/// A webhook held to `profile`, its URL not given: what cuts a post and
/// reads an answer.
pub(crate) fn target(profile: &Profile) -> Target {
    Target::teams_webhook_unaddressed()
        .identified(USER_AGENT)
        .limits(limits(profile).message(MESSAGE))
}

/// `announcement` cut into the messages a webhook held to `profile` takes.
pub(crate) fn thread(
    cuts: &Cuts,
    announcement: &Announcement,
    profile: &Profile,
) -> Result<Arc<Thread>, Untaken> {
    card::thread(cuts, &target(profile), announcement, profile, Offers::NONE)
}

/// The request for `step` of `announcement` to the webhook `url`, held to
/// `profile`, or why a webhook cannot take it.
pub(crate) fn request(
    (url, cuts): (&Secret<String>, &Cuts),
    (step, announcement): (&Step, &Announcement),
    profile: &Profile,
) -> Result<Request, Untaken> {
    let declined = match step {
        Step::Post => return posted((url, cuts), (announcement, 0), profile),
        Step::Chunk(index) => return posted((url, cuts), (announcement, *index), profile),
        Step::Crosspost => cannot("crosspost"),
        Step::OpenThread | Step::Rename(_) => cannot("open a thread"),
        Step::Pin | Step::Unpin => cannot("pin"),
        Step::Edit { .. } => cannot("edit a message; a bot, given app_id and app_password, can"),
        Step::Delete(_) => cannot("delete a message; a bot, given app_id and app_password, can"),
        Step::Deliver(_) | Step::Deliveries | Step::Updates(_) | Step::Deletes => {
            cannot("deliver to an inbox")
        }
    };
    Err(declined.into())
}

/// The post of message `index` of `announcement` to the webhook `url`.
fn posted(
    (url, cuts): (&Secret<String>, &Cuts),
    (announcement, index): (&Announcement, u32),
    profile: &Profile,
) -> Result<Request, Untaken> {
    let thread = thread(cuts, announcement, profile)?;
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    let target = target(profile).addressed(url.clone())?.sealed()?;
    Ok(target.request(&thread, index, &[])?)
}
