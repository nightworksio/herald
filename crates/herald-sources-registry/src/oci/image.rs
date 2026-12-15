use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use herald_core::{
    Attribute, Cursor, Draft, Event, Identity, Kind, Origin, PACKAGE, PACKAGE_TYPE, Polled,
    Problem, RELEASE_LINK, Visibility, prerelease_version, status, versioned,
};
use herald_kinds::{Poll, Probed, Unpolled};
use herald_ports::{Answered as _, Boxed};
use herald_wire::oci::wire;
use herald_wire::oci::{Dated, Failure, Reached, Repository};
use herald_wire::{SourceError, answered};
use jiff::{SignedDuration, Timestamp};
use lunarlight_http::DynHttp;

use super::probed;
use crate::docker_hub;
use crate::options::{unseen, waiting};

/// The kind of package a container image is.
const CONTAINER: &str = "container";

/// One repository of a registry, whose tags are its versions.
#[derive(Debug)]
pub(crate) struct Image {
    pub(crate) reached: Arc<Reached>,
    pub(crate) name: String,
    pub(crate) visibility: Visibility,
    pub(crate) waits: Option<SignedDuration>,
}

impl Image {
    /// The image `name` of `reached`, seen as `visibility`.
    pub(crate) fn new(reached: Arc<Reached>, name: String, visibility: Visibility) -> Self {
        Self {
            reached,
            name,
            visibility,
            waits: None,
        }
    }

    /// It, waiting for its first tag for `waits` where that gives how long
    /// (ADR-0122).
    pub(crate) fn waiting(self, waits: Option<SignedDuration>) -> Self {
        Self { waits, ..self }
    }

    /// Why a poll fails on a repository the registry has none of.
    fn missing(&self) -> Failure {
        Failure::answered(
            "repository",
            status::NOT_FOUND,
            format!(
                "{} has no repository {}; check repository, or set unpublished = \"wait\" where its first image is still to come",
                self.reached.name, self.name
            ),
        )
    }

    /// The repository as the registry reaches it.
    fn repository(&self) -> Repository<'_> {
        Repository {
            reached: &self.reached,
            name: &self.name,
        }
    }

    /// The name its events give as their project: the repository's, without
    /// Docker Hub's `library/` for an official image.
    pub(crate) fn project(&self) -> &str {
        if self.reached.docker_hub {
            docker_hub::project(&self.name)
        } else {
            &self.name
        }
    }

    /// Where its events come from: the registry, the repository's owner,
    /// and the repository, seen as its visibility.
    pub(crate) fn origin(&self) -> Origin {
        let owner = self.name.rsplit_once('/').map_or("", |(owner, _)| owner);
        Origin {
            visibility: self.visibility,
            ..Origin::of_package(super::KIND, &self.reached.name, owner, &self.name)
        }
    }

    fn identity(&self, tag: &str) -> Identity {
        Identity::new(format!(
            "{}/{}/{tag}",
            self.reached.name,
            self.name.to_ascii_lowercase()
        ))
    }

    async fn poll(
        &self,
        http: &dyn DynHttp,
        cursor: Option<&Cursor>,
        now: Timestamp,
    ) -> Result<Polled, Failure> {
        let repository = self.repository();
        let mut session = repository.session(http);
        let Some(listed) = repository.listed(&mut session).await? else {
            return match self.waits.filter(|_| unseen(cursor)) {
                Some(window) => waiting(window, cursor, now).map_err(|since| {
                    Failure::answered(
                        "unpublished_window",
                        status::NOT_FOUND,
                        format!(
                            "{} has had no repository {} since {since}, past unpublished_window, {}; check repository, or raise unpublished_window",
                            self.reached.name,
                            self.name,
                            herald_core::Duration(window).written()
                        ),
                    )
                }),
                None => Err(self.missing()),
            };
        };
        let seen: BTreeSet<&Identity> = cursor.iter().flat_map(|cursor| &cursor.seen).collect();
        let identified: Vec<(Identity, &String)> = listed
            .tags
            .iter()
            .map(|tag| (self.identity(tag), tag))
            .collect();
        let first = cursor.is_none_or(|cursor| cursor.seen.is_empty());
        let unseen: Vec<&(Identity, &String)> = identified
            .iter()
            .filter(|(identity, _)| !seen.contains(identity))
            .collect();
        let page = self.reached.reading.page;
        let reads = if cursor.is_none() && self.reached.backfill == 0 {
            0
        } else {
            page
        };
        let read: Vec<&(Identity, &String)> = unseen.iter().rev().take(reads).copied().collect();
        let mut polled = Polled {
            unread: identified
                .iter()
                .filter(|listed| {
                    if first {
                        !read.contains(listed)
                    } else {
                        seen.contains(&listed.0)
                    }
                })
                .map(|(identity, _)| identity.clone())
                .collect(),
            ..Polled::default()
        };
        let mark = cursor.and_then(|cursor| cursor.newest);
        for (identity, tag) in read {
            let Some(dated) = repository.dated(&mut session, tag).await? else {
                continue;
            };
            let occurred = dated.occurred(listed.answered, now);
            if mark.is_none_or(|mark| occurred >= mark) {
                polled.events.push(self.event(tag, occurred)?);
            } else {
                polled.unread.push(identity.clone());
            }
        }
        polled
            .events
            .sort_by_key(|event| std::cmp::Reverse(event.occurred()));
        if first || unseen.len() <= page {
            polled.newest = polled.events.iter().map(Event::occurred).chain(mark).max();
        }
        Ok(polled)
    }

    fn event(&self, tag: &str, occurred: Timestamp) -> Result<Event, Failure> {
        let mut attributes = versioned(tag.to_owned(), prerelease_version(tag));
        let package = self
            .name
            .split_once('/')
            .map_or(self.name.as_str(), |(_, package)| package);
        attributes.insert(PACKAGE.to_owned(), Attribute::Text(package.to_owned()));
        attributes.insert(
            PACKAGE_TYPE.to_owned(),
            Attribute::Text(CONTAINER.to_owned()),
        );
        let links = if self.reached.docker_hub && self.visibility == Visibility::Public {
            BTreeMap::from([(RELEASE_LINK.to_owned(), docker_hub::page(&self.name, tag))])
        } else {
            BTreeMap::new()
        };
        let draft = Draft {
            identity: self.identity(tag).as_str().to_owned(),
            kind: Kind::PACKAGE_VERSION,
            project: self.project().to_owned(),
            title: format!("{} {tag}", self.project()),
            attributes,
            body: String::new(),
            links,
            occurred,
        };
        Event::normalise(draft)
            .map(|event| event.seen_as(self.visibility).from_origin(self.origin()))
            .map_err(invalid)
    }

    /// What reaching the repository finds wrong: a token service the source
    /// may not trust, a credential the registry refuses, or a config blob
    /// redirected to an origin `blobs` does not name.
    pub(crate) async fn check(&self, http: &dyn DynHttp) -> Vec<Probed> {
        let repository = self.repository();
        let mut session = repository.session(http);
        let request = session.get(&format!("/v2/{}/tags/list?n=1", self.name));
        let answer = match session.send(request).await {
            Ok(answer) => answer,
            Err(failure) => return vec![probed(failure)],
        };
        if answer.status == status::NOT_FOUND {
            return vec![match self.waits {
                Some(window) => Probed::note(
                    "unpublished",
                    format!(
                        "{} has no repository {} yet; the source waits for its first image up to {} from the poll that first finds it missing",
                        self.reached.name,
                        self.name,
                        herald_core::Duration(window).written()
                    ),
                ),
                None => probed(self.missing()),
            }];
        }
        let tag = answered(wire::TAGS, &answer)
            .and_then(|()| wire::tags(self.reached.reading.parse, answer.whole()));
        let tag = match tag {
            Ok(tags) => tags.into_iter().next(),
            Err(error) => return vec![probed(Failure::read("repository", &error))],
        };
        let Some(tag) = tag else {
            return Vec::new();
        };
        match repository.dated(&mut session, &tag).await {
            Ok(Some(Dated {
                redirected: Some(origin),
                ..
            })) => vec![Probed::gap(
                "blobs",
                format!(
                    "the registry redirects {}'s config blobs to {origin}, which blobs does not name, so its tags take the time they are first seen; add it to blobs where it is the registry's own",
                    self.name
                ),
            )],
            Ok(_) => Vec::new(),
            Err(failure) => vec![probed(failure)],
        }
    }
}

/// Why a tag makes no event, as `problem` says.
pub(crate) fn invalid(problem: Problem) -> Failure {
    Failure::read(
        "repository",
        &SourceError::Invalid {
            what: wire::TAGS,
            problem,
        },
    )
}

impl Poll for Image {
    fn api(&self) -> &str {
        &self.reached.registry
    }

    fn bases(&self) -> &[String] {
        &self.reached.bases
    }

    fn remembered(&self) -> usize {
        self.reached.reading.remembered
    }

    fn unpublished_window(&self) -> Option<SignedDuration> {
        self.waits
    }

    fn polled<'a>(
        &'a self,
        http: &'a dyn DynHttp,
        cursor: Option<&'a Cursor>,
        now: Timestamp,
    ) -> Boxed<'a, Result<Option<Polled>, Unpolled>> {
        Box::pin(async move {
            self.poll(http, cursor, now)
                .await
                .map(Some)
                .map_err(Unpolled::unread)
        })
    }

    fn probed<'a>(&'a self, http: &'a dyn DynHttp) -> Boxed<'a, Vec<Probed>> {
        Box::pin(self.check(http))
    }
}
