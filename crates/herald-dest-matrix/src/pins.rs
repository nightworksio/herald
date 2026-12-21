//! The room's pinned events: one list every member who may pin writes
//! whole, so each step reads it, changes the route's own pins in it and
//! writes it back with every other pin as it was.

use herald_chat::{Reading, Stopped};
use herald_core::{Announcement, Facts, Marker, PinLookups, Sent, status};
use herald_ports::Answered as _;
use lunarlight_chat::{Pins, Posted, Target, Vendor};
use lunarlight_http::{Http, Response};
use serde::Deserialize;
use serde_json::Value;

use crate::request::segment;
use crate::target::once;

/// Why no pin is changed: what the homeserver says is pinned is not the
/// whole of a list.
const UNREAD: &str = "the homeserver's list of the room's pinned events could not be read, so herald changes no pin in it";

/// The content of the room's pinned events.
#[derive(Deserialize)]
struct Pinned {
    #[serde(default)]
    pinned: Vec<String>,
}

/// Whether `pins`, read from `response`, are every event it says is pinned;
/// a room that never pinned one has no list.
fn complete(pins: &Pins, response: &Response) -> bool {
    response.status == status::NOT_FOUND
        || serde_json::from_slice::<Value>(response.whole())
            .ok()
            .filter(Value::is_object)
            .and_then(|read| Pinned::deserialize(read).ok())
            .is_some_and(|listed| listed.pinned == pins.events())
}

/// The route's room and its pins, read and written through `reading`.
pub(crate) struct Pinning<'a, H: ?Sized> {
    pub(crate) target: &'a Target,
    pub(crate) reading: Reading<'a, H>,
    pub(crate) lookups: PinLookups,
}

impl<H: Http + ?Sized> Pinning<'_, H> {
    /// The room's pinned events.
    pub(crate) async fn held(&self) -> Result<Pins, Stopped> {
        self.reading
            .asked(self.target.pins()?, |response| {
                let pins = self.target.read_pins(response)?;
                Ok(complete(&pins, response).then_some(pins))
            })
            .await?
            .ok_or_else(|| Stopped::Told(Sent::Refused(UNREAD.to_owned())))
    }

    /// Writes `wanted` over `held`, where they differ.
    async fn write(&self, held: &Pins, wanted: &Pins) -> Result<Sent, Stopped> {
        if wanted != held {
            self.reading
                .asked(once(self.target.repin(wanted)?), |response| {
                    self.target.read(response)
                })
                .await?;
        }
        Ok(Sent::Landed(Facts::default()))
    }

    /// Pins `post` after the room's other pins.
    pub(crate) async fn pin(&self, post: &Posted) -> Result<Sent, Stopped> {
        let held = self.held().await?;
        self.write(&held, &held.clone().with(post)).await
    }

    /// Unpins `post`, which a withdrawal is about to redact (ADR-0048).
    pub(crate) async fn withdraw(&self, post: &Posted) -> Result<Sent, Stopped> {
        let held = self.held().await?;
        self.write(&held, &held.clone().without(post)).await
    }

    /// Unpins the route's pins before `post`: the one the store remembers,
    /// or else each of herald's own that carries the route's marker
    /// (ADR-0011).
    pub(crate) async fn unpin(
        &self,
        post: &Posted,
        announcement: &Announcement,
    ) -> Result<Sent, Stopped> {
        let held = self.held().await?;
        let stale = match &announcement.replaces {
            Some(earlier) => Posted::kept(Vendor::Matrix, earlier).into_iter().collect(),
            None => self.routed(&held, post, &announcement.marks.route).await?,
        };
        let wanted = stale
            .iter()
            .filter(|earlier| earlier.id() != post.id())
            .fold(held.clone(), Pins::without);
        self.write(&held, &wanted).await
    }

    /// The pins in `held`, other than `post`, that herald's own account sent
    /// and that carry the route's marker `route`. A pin that names no event,
    /// or one that is gone, is not counted.
    async fn routed(
        &self,
        held: &Pins,
        post: &Posted,
        route: &Marker,
    ) -> Result<Vec<Posted>, Stopped> {
        let candidates: Vec<&String> = held
            .events()
            .iter()
            .filter(|pin| Some(pin.as_str()) != post.id())
            .collect();
        if let Some(over) = self.lookups.over(candidates.len()) {
            return Err(Stopped::Told(Sent::Refused(over)));
        }
        let account = self.reading.account(self.target).await?;
        let mut stale = Vec::new();
        for pin in candidates {
            segment(pin)?;
            let Ok(message) = Posted::kept(Vendor::Matrix, pin) else {
                continue;
            };
            let found = self
                .reading
                .asked(self.target.message(&message)?, |response| {
                    if response.status == status::NOT_FOUND {
                        return Ok(None);
                    }
                    self.target.read_message(&account, &message, response)
                })
                .await?;
            if found.is_some_and(|found| found.route() == Some(route.as_str())) {
                stale.push(message);
            }
        }
        Ok(stale)
    }
}
