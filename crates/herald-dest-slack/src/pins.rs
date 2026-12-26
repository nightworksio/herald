//! The route's earlier pins, unpinned once its newest announcement is
//! pinned.

use herald_chat::{Reading, Stopped};
use herald_core::{Facts, Marker, Sent};
use lunarlight_chat::{Act, Posted, Target};
use lunarlight_http::Http;

use crate::asked::{Announcing, posted, recorded};
use crate::identity::Identity;
use crate::slack::Slack;

/// Unpins the route's earlier pins from its channel `target` through `http`:
/// the one the store remembers, or else each of herald's own pins that
/// carries the route's marker. The announcement's own pin stays (ADR-0011).
pub(crate) async fn unpinned<H: Http + ?Sized>(
    slack: &Slack,
    http: &H,
    target: &Target,
    announcing: Announcing<'_>,
) -> Result<Sent, Stopped> {
    let post = posted(announcing.entry)?;
    let reading = slack.reading(http);
    let marks = &announcing.announcement.marks;
    let stale = match &announcing.announcement.replaces {
        Some(remembered) => vec![recorded(remembered)?],
        None => routed(slack, &reading, target, (&post, &marks.route)).await?,
    };
    for earlier in stale.iter().filter(|earlier| earlier.id() != post.id()) {
        reading
            .asked(target.unpin(earlier)?, |response| {
                target.read_act(Act::Unpin, response)
            })
            .await?;
    }
    Ok(Sent::Landed(Facts::default()))
}

/// The messages pinned in the channel `target`, other than `post`, that
/// herald's own identity posted and whose metadata, which a listing of pins
/// leaves out, carries the route's marker `route`.
async fn routed<H: Http + ?Sized>(
    slack: &Slack,
    reading: &Reading<'_, H>,
    target: &Target,
    (post, route): (&Posted, &Marker),
) -> Result<Vec<Posted>, Stopped> {
    let identity = Identity::of(slack, reading, target).await?;
    let pinned = reading
        .asked(target.pinned_messages(None)?, |response| {
            let page = target.read_pinned_messages(&identity.account, response)?;
            Ok(identity.own(page.found().to_vec(), response))
        })
        .await?;
    let earlier: Vec<&Posted> = pinned
        .iter()
        .map(|found| found.posted())
        .filter(|earlier| earlier.id() != post.id())
        .collect();
    if let Some(over) = slack.pin_lookups.over(earlier.len()) {
        return Err(Stopped::Told(Sent::Refused(over)));
    }
    let mut stale = Vec::new();
    for message in earlier {
        let found = reading
            .asked(target.message(message)?, |response| {
                let found = target.read_message(&identity.account, message, response)?;
                Ok(identity.own(found, response))
            })
            .await?;
        if found
            .iter()
            .any(|found| found.route() == Some(route.as_str()))
        {
            stale.push(message.clone());
        }
    }
    Ok(stale)
}
