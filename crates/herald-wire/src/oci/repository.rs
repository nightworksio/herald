//! One repository of a registry: its tags, and when each tag's image was
//! created.

use std::collections::BTreeSet;

use herald_core::{status, unreserved};
use herald_ports::Answered as _;
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::{DynHttp, Request, Response};

use super::session::{Blob, Failure, Reached, Session};
use super::wire::{self, Manifested};
use crate::answered;

/// How far past the round's time a tag's time may fall before it is not
/// believed, as whoever pushes an image writes its `created` and the
/// registry its `Date`.
const AHEAD: SignedDuration = SignedDuration::from_mins(5);

/// One repository of the registry `reached` reaches, named `name`.
#[derive(Debug, Clone, Copy)]
pub struct Repository<'a> {
    /// The registry.
    pub reached: &'a Reached,
    /// The repository's name, as the registry names it.
    pub name: &'a str,
}

/// A repository's listing: each tag, those that move left out, and when
/// the registry answered it.
#[derive(Debug)]
pub struct Listed {
    /// Each tag, in the order the registry lists them.
    pub tags: Vec<String>,
    /// When the registry answered the first page.
    pub answered: Option<Timestamp>,
}

/// What reading a tag's manifest found of when its image was created.
#[derive(Debug, Default)]
pub struct Dated {
    /// The time the image says it was created, past the epoch.
    pub created: Option<Timestamp>,
    /// When the registry answered for the tag.
    pub seen: Option<Timestamp>,
    /// Where its config blob was redirected that the source may not reach.
    pub redirected: Option<String>,
}

impl Dated {
    /// When its tag was created: the image's own time, else when the
    /// registry answered for the tag, else `answered`, when it answered its
    /// listing, else `now`, each believed only up to [`AHEAD`] past `now`.
    #[must_use]
    pub fn occurred(&self, answered: Option<Timestamp>, now: Timestamp) -> Timestamp {
        let latest = now.checked_add(AHEAD).unwrap_or(now);
        let believed = |time: Option<Timestamp>| time.filter(|time| *time <= latest);
        believed(self.created)
            .or_else(|| believed(self.seen))
            .or_else(|| believed(answered))
            .unwrap_or(now)
    }
}

/// What reading a repository found for a source that names it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pulled {
    /// Every tag, those that move left out, in the order the registry
    /// lists them.
    pub tags: Vec<String>,
    /// Each tag read, with when its image was created.
    pub dated: Vec<(String, Timestamp)>,
}

impl<'a> Repository<'a> {
    /// One poll's requests to it through `http`, for a token that pulls it.
    #[must_use]
    pub fn session(self, http: &'a dyn DynHttp) -> Session<'a> {
        Session::new(self.reached, http, format!("repository:{}:pull", self.name))
    }

    /// Every tag it lists, page by page, those that move left out; none
    /// where the registry answers that it has no such repository.
    ///
    /// # Errors
    ///
    /// When the registry cannot be reached or read, lists a tag twice, or
    /// lists more than the most tags it reads.
    pub async fn listed(self, session: &mut Session<'_>) -> Result<Option<Listed>, Failure> {
        let reading = self.reached.reading;
        let page = self.reached.listed_page;
        let mut tags: Vec<String> = Vec::new();
        let mut known = BTreeSet::new();
        let mut answered_at = None;
        let mut first = true;
        loop {
            let last = tags
                .last()
                .map(|last| format!("&last={}", unreserved(last)))
                .unwrap_or_default();
            let path = format!("/v2/{}/tags/list?n={page}{last}", self.name);
            let request = session.get(&path).accepting(herald_core::media::JSON);
            let answer = session.send(request).await?;
            if first && answer.status == status::NOT_FOUND {
                return Ok(None);
            }
            first = false;
            answered(wire::TAGS, &answer).map_err(|error| Failure::read("repository", &error))?;
            answered_at = answered_at.or_else(|| answer.date());
            let listed = wire::tags(reading.parse, answer.whole())
                .map_err(|error| Failure::read("repository", &error))?;
            if let Some(repeated) = listed.iter().find(|tag| known.contains(*tag)) {
                return Err(Failure::at(
                    "registry",
                    format!(
                        "the registry listed {}'s tag \"{repeated}\" twice; it does not page its tags by last",
                        self.name
                    ),
                ));
            }
            let more = !listed.is_empty()
                && (crate::link::next(&answer).is_some() || listed.len() >= page);
            known.extend(listed.iter().cloned());
            tags.extend(listed);
            if tags.len() > self.reached.most_tags {
                return Err(Failure::at(
                    "most_tags",
                    format!(
                        "{} lists more than {} tags, most_tags; raise it, or name another repository",
                        self.name, self.reached.most_tags
                    ),
                ));
            }
            if !more {
                break;
            }
        }
        tags.retain(|tag| !self.reached.moving.iter().any(|glob| glob.matches(tag)));
        Ok(Some(Listed {
            tags,
            answered: answered_at,
        }))
    }

    fn manifest(self, session: &Session<'_>, reference: &str) -> Request {
        session
            .get(&format!("/v2/{}/manifests/{reference}", self.name))
            .accepting(wire::MANIFESTS)
    }

    /// When the image `tag` names was created, as its manifest, its first
    /// platform's manifest or its config says; nothing where the tag is
    /// gone.
    ///
    /// # Errors
    ///
    /// When the registry cannot be reached, or a manifest or config cannot
    /// be read.
    pub async fn dated(
        self,
        session: &mut Session<'_>,
        tag: &str,
    ) -> Result<Option<Dated>, Failure> {
        let answer = session.send(self.manifest(session, tag)).await?;
        if answer.status == status::NOT_FOUND {
            return Ok(None);
        }
        let mut dated = Dated {
            seen: answer.date(),
            ..Dated::default()
        };
        let mut manifested = self.manifested(&answer)?;
        if let Manifested::Platform(digest) = &manifested {
            let answer = session.send(self.manifest(session, digest)).await?;
            manifested = self.manifested(&answer)?;
        }
        match manifested {
            Manifested::Created(created) => dated.created = Some(created),
            Manifested::Platform(_) => {}
            Manifested::Config(digest) => {
                let request = session.get(&format!("/v2/{}/blobs/{digest}", self.name));
                match session.blob(request).await? {
                    Blob::Read(answer) => {
                        answered(wire::CONFIG, &answer)
                            .and_then(|()| {
                                wire::created(self.reached.reading.parse, answer.whole())
                            })
                            .map(|created| dated.created = created)
                            .map_err(|error| Failure::read("repository", &error))?;
                    }
                    Blob::Redirected(origin) => dated.redirected = Some(origin),
                }
            }
        }
        Ok(Some(dated))
    }

    fn manifested(self, answer: &Response) -> Result<Manifested, Failure> {
        answered(wire::MANIFEST, answer)
            .and_then(|()| wire::manifested(self.reached.reading.parse, answer.whole()))
            .map_err(|error| Failure::read("repository", &error))
    }

    /// Every tag it lists, those that move left out, and when each of the
    /// last `most` it lists that `unseen` holds of was created, asked
    /// through `http` in the round at `now`, which bounds any time an image
    /// claims.
    ///
    /// # Errors
    ///
    /// As [`Repository::listed`] and [`Repository::dated`] fail, and where
    /// the registry has no such repository.
    pub async fn pulled(
        self,
        http: &'a dyn DynHttp,
        unseen: &(dyn Fn(&str) -> bool + Sync),
        most: usize,
        now: Timestamp,
    ) -> Result<Pulled, Failure> {
        let mut session = self.session(http);
        let listed = self.listed(&mut session).await?.ok_or_else(|| {
            Failure::answered(
                "repository",
                status::NOT_FOUND,
                format!("the registry has no repository {}", self.name),
            )
        })?;
        let mut dated = Vec::new();
        for tag in listed
            .tags
            .iter()
            .rev()
            .filter(|tag| unseen(tag.as_str()))
            .take(most)
        {
            if let Some(tagged) = self.dated(&mut session, tag).await? {
                dated.push((tag.clone(), tagged.occurred(listed.answered, now)));
            }
        }
        Ok(Pulled {
            tags: listed.tags,
            dated,
        })
    }
}
