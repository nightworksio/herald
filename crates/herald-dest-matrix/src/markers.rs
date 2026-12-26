use herald_chat::{Listed, Stopped};
use herald_core::{Entry, Facts, Key, Marker, Step};
use herald_ports::{MarkedThread, Markers, MarkersError};
use lunarlight_chat::{Cursor, Error, Found, Posted};
use lunarlight_http::{Http, Response};

use crate::matrix::Matrix;
use crate::read::{json, text};
use crate::target::placed;

/// A Matrix room read back for the markers herald's own messages carry
/// (ADR-0005, ADR-0011).
#[derive(Debug)]
pub struct MatrixMarkers<'a, H> {
    matrix: &'a Matrix,
    http: H,
}

impl<'a, H: Http> MatrixMarkers<'a, H> {
    /// The markers in the room `matrix` posts to, read through `http`.
    #[must_use]
    pub fn new(matrix: &'a Matrix, http: H) -> Self {
        Self { matrix, http }
    }

    /// What the room holds of the post marked `marker`: the post, each
    /// message in its thread that herald's own account sent, oldest first,
    /// and whether the post is pinned.
    async fn marked(
        &self,
        marker: &Marker,
    ) -> Result<Option<(Posted, Vec<Posted>, bool)>, Stopped> {
        let target = placed(self.matrix)?;
        let reading = self.matrix.reading(&self.http);
        let account = reading.account(&target).await?;
        let carries = |found: &Found| found.marker() == Some(marker.as_str());
        let own = reading
            .messages(
                |from| target.history(&account, from),
                |response| {
                    let page = target.read_history(&account, response)?;
                    Ok::<_, Error>(continued(page.into(), response))
                },
                carries,
            )
            .await?;
        let Some(post) = own.iter().find(|found| carries(found)).map(Found::posted) else {
            return Ok(None);
        };
        let replies = own
            .iter()
            .rev()
            .filter(|found| found.replies_to() == post.id())
            .map(|found| found.posted().clone())
            .collect();
        let pinned = self
            .matrix
            .pinning(&target, reading)
            .held()
            .await?
            .holds(post);
        Ok(Some((post.clone(), replies, pinned)))
    }
}

/// `page`, read from `response`, and the page after it, which the
/// homeserver names by `end` for as long as the room may hold more, however
/// few of its events the page holds.
fn continued(page: Listed, response: &Response) -> Listed {
    Listed {
        next: text(&json(response), "end").map(Cursor::new),
        ..page
    }
}

/// `message` as the ledger records one read back.
fn read_back(message: &Posted) -> Facts {
    Facts {
        message: message.id().map(ToOwned::to_owned),
        ..Facts::default()
    }
}

impl<H: Http> Markers for MatrixMarkers<'_, H> {
    fn threads(
        &self,
        _: &Marker,
    ) -> impl Future<Output = Result<Vec<MarkedThread>, MarkersError>> + Send {
        std::future::ready(Ok(Vec::new()))
    }

    async fn entry(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, MarkersError> {
        let Some((post, replies, pinned)) = self.marked(marker).await? else {
            return Ok(None);
        };
        let mut entry = Entry::new(*key).landed(Step::Post, read_back(&post));
        for (index, reply) in (1..).zip(&replies) {
            entry = entry.landed(Step::Chunk(index), read_back(reply));
        }
        if pinned {
            entry = entry
                .landed(Step::Pin, Facts::default())
                .landed(Step::Unpin, Facts::default());
        }
        Ok(Some(entry))
    }
}
