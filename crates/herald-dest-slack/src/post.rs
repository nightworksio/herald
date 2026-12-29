//! An announcement as the post Lunarlight's chat cuts into Slack's messages.

use std::sync::Arc;

use herald_chat::{Untaken, post, web};
use herald_core::{Acts, Announcement, Doing, Offered, Phrase, Wording};
use lunarlight_chat::{Button, Confirm, Error, Mention, Post, Style, Thread};

use crate::interact::SUBSCRIBE;
use crate::request::user_id;
use crate::slack::Slack;
use crate::target::posting;

/// `announcement` cut into the messages the route is sent: the one cut each
/// step of it shares.
pub(crate) fn thread(slack: &Slack, announcement: &Announcement) -> Result<Arc<Thread>, Untaken> {
    let target = posting(slack)?;
    let post = written(slack, announcement)?;
    Ok(slack.cuts.cut(&target, post, &slack.profile())?)
}

/// `announcement` as a post: its marks, whom it mentions, each written as
/// Slack writes a member's id, the buttons it offers and its link.
fn written(slack: &Slack, announcement: &Announcement) -> Result<Post, Error> {
    let marks = &announcement.marks;
    let marked = post(announcement)?
        .marker(marks.announcement.as_str())?
        .route(marks.route.as_str())?;
    let mentioning = announcement
        .mentioned
        .iter()
        .chain(announcement.mentioned_after.iter().flatten())
        .filter(|user| user_id(user))
        .map(|user| Mention::user(user))
        .fold(marked, Post::mention);
    let post = offering(slack, announcement)?
        .into_iter()
        .fold(mentioning, Post::button);
    match &announcement.link {
        Some(link) => post.link(&web(link)),
        None => Ok(post),
    }
}

/// The button that subscribes to `announcement`'s project, or unsubscribes a
/// member already subscribed, where the route offers one, then a button for
/// each offer the announcement carries (ADR-0098).
fn offering(slack: &Slack, announcement: &Announcement) -> Result<Vec<Button>, Error> {
    let wording = &slack.wording;
    let subscribe = slack
        .route
        .subscribe
        .as_ref()
        .filter(|subscribe| subscribe.button)
        .map(|_| {
            let label = wording.text(Phrase::SubscribeButton);
            Button::action(label, SUBSCRIBE, Style::Secondary)?.plain_value(&announcement.project)
        });
    let offered = announcement.acts.iter().flat_map(|acts| {
        acts.offered
            .iter()
            .map(move |offered| pressing((acts, offered), wording))
    });
    subscribe.into_iter().chain(offered).collect()
}

/// The button for `offered`, one of `acts`, labelled as `wording` words it
/// and naming its offer; each but Review opens Slack's confirm dialog naming
/// the pull request, its short head and what a press will do (ADR-0098,
/// ADR-0105).
fn pressing((acts, offered): (&Acts, &Offered), wording: &Wording) -> Result<Button, Error> {
    let button = Button::action(&wording.label(offered), &offered.button(), Style::Secondary)?;
    if !offered.verb.signs_in() {
        return Ok(button);
    }
    let doing = Doing {
        verb: offered.verb,
        repository: acts.target.repository.clone(),
        number: acts.target.number,
        head: acts.target.head.clone(),
        job: acts.target.job.as_ref().map(|job| job.job.clone()),
        snoozes: offered.snoozes,
    };
    button.confirm(Confirm::new(
        wording.text(Phrase::ConfirmTitle),
        &wording.acting(&doing, str::to_owned),
        wording.text(Phrase::ConfirmButton),
        wording.text(Phrase::CancelButton),
    )?)
}
