use herald_chat::Stopped;
use herald_core::{Entry, Facts, Key, Marker, Marks, Sent, Step};
use herald_ports::{Learned, MarkedThread, Markers, MarkersError};
use lunarlight_chat::{Found, Page, Posted, Vendor};
use lunarlight_http::{Http, Response};
use serde_json::Value;

use crate::mastodon::Mastodon;
use crate::read::{UNNAMED, json, text};
use crate::target::placed;

/// What opens a link's target in a status's HTML.
const HREF: &str = "href=\"";

/// A Mastodon account's statuses read back for the markers herald's own
/// statuses carry (ADR-0005, ADR-0011).
#[derive(Debug)]
pub struct MastodonMarkers<'a, H> {
    mastodon: &'a Mastodon,
    http: H,
}

impl<'a, H: Http> MastodonMarkers<'a, H> {
    /// The markers in the statuses of the account `mastodon` posts as, read
    /// through `http`.
    #[must_use]
    pub fn new(mastodon: &'a Mastodon, http: H) -> Self {
        Self { mastodon, http }
    }

    /// The post marked `marker` and each reply in the chain under it, oldest
    /// first: nothing where the account's statuses, read back page by page
    /// until a page holds the post, hold none.
    ///
    /// # Errors
    ///
    /// Where the server could not be asked, would not answer or answered
    /// what cannot be read, or names the account an id it gives none.
    async fn marked(&self, marker: &Marker) -> Result<Vec<Posted>, Stopped> {
        let target = placed(self.mastodon)?;
        let reading = self.mastodon.reading(&self.http);
        let account = reading.account(&target).await?;
        if account
            .id()
            .is_none_or(|id| Posted::kept(Vendor::Mastodon, id).is_err())
        {
            return Err(Stopped::Told(Sent::Refused(UNNAMED.to_owned())));
        }
        let post = Learned::new();
        let own = reading
            .messages(
                |older| target.history(&account, older),
                |response| {
                    let page = target.read_history(&account, response)?;
                    if let Some(found) = carrying(&page, response, marker) {
                        post.learn(found);
                    }
                    Ok(page)
                },
                |found| Some(found.posted()) == post.get(),
            )
            .await?;
        let mut chain: Vec<Posted> = post.get().cloned().into_iter().collect();
        for _ in &own {
            let Some(reply) = chain
                .last()
                .and_then(|before| own.iter().find(|found| found.replies_to() == before.id()))
            else {
                break;
            };
            chain.push(reply.posted().clone());
        }
        Ok(chain)
    }
}

/// The newest status of `page`, which `response` holds, that is the post
/// marked `marker`.
fn carrying(page: &Page, response: &Response, marker: &Marker) -> Option<Posted> {
    let listed = json(response);
    let ids: Vec<String> = listed
        .as_array()?
        .iter()
        .filter(|status| carries(status, marker))
        .filter_map(|status| text(status, "id"))
        .collect();
    page.found()
        .iter()
        .map(Found::posted)
        .find(|posted| ids.iter().any(|id| posted.id() == Some(id)))
        .cloned()
}

/// Whether `status` is the post marked `marker`: no reply, and its last link
/// carries the marker. A post ends with its own link, so one before it is
/// the text's, which may carry the marker of another announcement.
fn carries(status: &Value, marker: &Marker) -> bool {
    text(status, "content")
        .filter(|_| text(status, "in_reply_to_id").is_none())
        .unwrap_or_default()
        .rsplit_once(HREF)
        .and_then(|(_, rest)| rest.split_once('"'))
        .and_then(|(link, _)| Marks::carried(link))
        .is_some_and(|(_, announcement)| announcement == marker.as_str())
}

/// `message` as the ledger records one read back.
fn read_back(message: &Posted) -> Facts {
    Facts {
        message: message.id().map(ToOwned::to_owned),
        thread: None,
        permalink: message.permalink().map(ToOwned::to_owned),
    }
}

impl<H: Http> Markers for MastodonMarkers<'_, H> {
    fn threads(
        &self,
        _: &Marker,
    ) -> impl Future<Output = Result<Vec<MarkedThread>, MarkersError>> + Send {
        std::future::ready(Ok(Vec::new()))
    }

    async fn entry(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, MarkersError> {
        let chain = self.marked(marker).await?;
        let Some((post, replies)) = chain.split_first() else {
            return Ok(None);
        };
        let entry = Entry::new(*key).landed(Step::Post, read_back(post));
        Ok(Some(
            (1..).zip(replies).fold(entry, |entry, (index, reply)| {
                entry.landed(Step::Chunk(index), read_back(reply))
            }),
        ))
    }
}
