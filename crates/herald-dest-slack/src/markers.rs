use herald_chat::Stopped;
use herald_core::{Entry, Facts, Key, Marker, Step};
use herald_ports::{MarkedThread, Markers, MarkersError};
use lunarlight_chat::Found;
use lunarlight_http::Http;

use crate::identity::Identity;
use crate::request::webhook_cannot;
use crate::slack::Slack;
use crate::target::placed;

/// A Slack channel read back for the markers herald's own messages carry in
/// their metadata (ADR-0005, ADR-0011).
#[derive(Debug)]
pub struct SlackMarkers<'a, H> {
    slack: &'a Slack,
    http: H,
}

impl<'a, H: Http> SlackMarkers<'a, H> {
    /// The markers in the channel `slack` posts to, read through `http`.
    #[must_use]
    pub fn new(slack: &'a Slack, http: H) -> Self {
        Self { slack, http }
    }

    /// The post marked `marker` in the channel, and herald's own replies in
    /// its thread, oldest first.
    async fn marked(&self, marker: &Marker) -> Result<Option<(Found, Vec<Found>)>, Stopped> {
        let token = self
            .slack
            .credential
            .bot()
            .ok_or(webhook_cannot("read a channel's messages"))?;
        let target = placed(self.slack, token)?;
        let reading = self.slack.reading(&self.http);
        let identity = Identity::of(self.slack, &reading, &target).await?;
        let account = &identity.account;
        let carries = |found: &Found| found.marker() == Some(marker.as_str());
        let history = reading
            .messages(
                |from| target.history(account, from),
                |response| {
                    let page = target.read_history(account, response)?;
                    Ok(identity.listed(&page, response))
                },
                carries,
            )
            .await?;
        let Some(post) = history.into_iter().find(carries) else {
            return Ok(None);
        };
        let root = post.posted();
        let replies = reading
            .messages(
                |from| target.replies(account, root, from),
                |response| {
                    let page = target.read_replies(account, root, response)?;
                    Ok(identity.listed(&page, response))
                },
                |_| false,
            )
            .await?;
        Ok(Some((post, replies)))
    }
}

/// `message` as the ledger records one read back.
fn read_back(message: &Found) -> Facts {
    Facts {
        message: message.posted().id().map(ToOwned::to_owned),
        ..Facts::default()
    }
}

impl<H: Http> Markers for SlackMarkers<'_, H> {
    fn threads(
        &self,
        _: &Marker,
    ) -> impl Future<Output = Result<Vec<MarkedThread>, MarkersError>> + Send {
        std::future::ready(Ok(Vec::new()))
    }

    async fn entry(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, MarkersError> {
        let Some((post, replies)) = self.marked(marker).await? else {
            return Ok(None);
        };
        let mut entry = Entry::new(*key).landed(Step::Post, read_back(&post));
        for (index, reply) in (1..).zip(&replies) {
            entry = entry.landed(Step::Chunk(index), read_back(reply));
        }
        if post.pinned() == Some(true) {
            entry = entry
                .landed(Step::Pin, Facts::default())
                .landed(Step::Unpin, Facts::default());
        }
        Ok(Some(entry))
    }
}
