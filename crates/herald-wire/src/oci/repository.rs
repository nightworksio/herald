//! One repository of a registry: its tags, and when each tag's image was
//! created.

use jiff::{SignedDuration, Timestamp};
use lunarlight_http::DynHttp;
use lunarlight_oci::{Digest, Kind, MOST_REPOSITORIES, Manifest};

use super::failure::{Failure, REGISTRY, Stopped, UNPARSED, found};
use super::reached::Reached;
use super::wire;
use crate::SourceError;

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

/// What a manifest says of when its image was created, or where to read on.
enum Manifested {
    /// The time it names.
    Created(Timestamp),
    /// An index, whose first image has this digest.
    Platform(Digest),
    /// An image, whose config has this digest.
    Config(Digest),
}

/// One poll's requests to a repository, its registry's challenge answered
/// once and each request after it asked with what that gave.
pub struct Session<'a> {
    reached: &'a Reached,
    http: &'a dyn DynHttp,
    pull: lunarlight_oci::Session,
}

impl<'a> Repository<'a> {
    /// One poll's requests to it through `http`, for a token that pulls it.
    ///
    /// # Errors
    ///
    /// Where its registry is asked at no such address or with no such
    /// credential, or takes no repository of its name.
    pub fn session(self, http: &'a dyn DynHttp) -> Result<Session<'a>, Failure> {
        let registry = self.reached.registry(MOST_REPOSITORIES)?;
        let pull = lunarlight_oci::Session::pull(&registry, self.name).map_err(|_| {
            Failure::at(
                "repository",
                format!("the registry takes no repository named \"{}\"", self.name),
            )
        })?;
        Ok(Session {
            reached: self.reached,
            http,
            pull,
        })
    }

    /// Every tag it lists, those that move left out, and when each of the
    /// last `most` it lists that `unseen` holds of was created, asked
    /// through `http` in the round at `now`, which bounds any time an image
    /// claims.
    ///
    /// # Errors
    ///
    /// As [`Session::listed`] and [`Session::dated`] fail, and where the
    /// registry has no such repository.
    pub async fn pulled(
        self,
        http: &'a dyn DynHttp,
        unseen: &(dyn Fn(&str) -> bool + Sync),
        most: usize,
        now: Timestamp,
    ) -> Result<Pulled, Failure> {
        let mut session = self.session(http)?;
        let listed = session.listed().await?.ok_or_else(|| {
            Failure::answered(
                "repository",
                herald_core::status::NOT_FOUND,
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
            if let Some(tagged) = session.dated(tag).await? {
                dated.push((tag.clone(), tagged.occurred(listed.answered, now)));
            }
        }
        Ok(Pulled {
            tags: listed.tags,
            dated,
        })
    }
}

impl Session<'_> {
    /// The failure `stopped` is of reading `what` of the repository.
    fn failed(&self, stopped: &Stopped, what: &'static str) -> Failure {
        stopped.failure("repository", what, self.pull.scope())
    }

    /// Why its tags were not listed, as `stopped` says.
    fn unlisted(&self, stopped: &Stopped) -> Failure {
        let name = self.pull.repository();
        match stopped.error.reason() {
            Kind::TooMany => Failure::at(
                "most_tags",
                format!(
                    "{name} lists more than {} tags, most_tags; raise it, or name another repository",
                    self.reached.most_tags
                ),
            ),
            Kind::Repeated => Failure::at(
                REGISTRY,
                format!(
                    "the registry listed a tag of {name} twice; it does not page its tags by last"
                ),
            ),
            _ => self.failed(stopped, wire::TAGS),
        }
    }

    /// Every tag it lists, page by page, those that move left out; none
    /// where the registry answers that it has no such repository.
    ///
    /// # Errors
    ///
    /// When the registry cannot be reached or read, lists a tag twice, or
    /// lists more than the most tags it reads.
    pub async fn listed(&mut self) -> Result<Option<Listed>, Failure> {
        let tags = Ok(self.pull.tags());
        let listing = found(self.reached, self.http, tags)
            .await
            .map_err(|stopped| self.unlisted(&stopped))?;
        Ok(listing.map(|listing| {
            let moves = |tag: &String| self.reached.moving.iter().any(|glob| glob.matches(tag));
            Listed {
                answered: listing.date(),
                tags: listing
                    .entries()
                    .iter()
                    .map(ToString::to_string)
                    .filter(|tag| !moves(tag))
                    .collect(),
            }
        }))
    }

    /// The first tag it lists, asked for alone, where it lists any; none
    /// where the registry answers that it has no such repository.
    ///
    /// # Errors
    ///
    /// When the registry cannot be reached or read.
    pub async fn first(&mut self) -> Result<Option<Option<String>>, Failure> {
        let tags = Ok(self.pull.tags().first_page(1));
        let listing = found(self.reached, self.http, tags)
            .await
            .map_err(|stopped| self.unlisted(&stopped))?;
        Ok(listing.map(|listing| listing.entries().first().map(ToString::to_string)))
    }

    /// What the manifest `target` names says, with when the registry
    /// answered it; none where it has none.
    async fn manifested(
        &mut self,
        target: &str,
    ) -> Result<Option<(Manifested, Option<Timestamp>)>, Failure> {
        let fetch = self.pull.manifest(target);
        found(self.reached, self.http, fetch)
            .await
            .map_err(|stopped| self.failed(&stopped, wire::MANIFEST))?
            .map(|fetched| Ok((Manifested::of(fetched.manifest())?, fetched.date())))
            .transpose()
    }

    /// When the image `tag` names was created, as its manifest, its first
    /// platform's manifest or its config says; nothing where the tag is
    /// gone.
    ///
    /// # Errors
    ///
    /// When the registry cannot be reached, or a manifest or config cannot
    /// be read.
    pub async fn dated(&mut self, tag: &str) -> Result<Option<Dated>, Failure> {
        let Some((mut manifested, seen)) = self.manifested(tag).await? else {
            return Ok(None);
        };
        if let Manifested::Platform(digest) = &manifested {
            let platform = self.manifested(&digest.to_string()).await?;
            (manifested, _) =
                platform.ok_or_else(|| Failure::missing("repository", wire::MANIFEST))?;
        }
        let mut dated = Dated {
            seen,
            ..Dated::default()
        };
        match manifested {
            Manifested::Created(created) => dated.created = Some(created),
            Manifested::Platform(_) => {}
            Manifested::Config(digest) => self.configured(&digest, &mut dated).await?,
        }
        Ok(Some(dated))
    }

    /// When the config `digest` names says its image was created, or where
    /// it was redirected that the source may not reach, told to `dated`.
    async fn configured(&mut self, digest: &Digest, dated: &mut Dated) -> Result<(), Failure> {
        let blob = self.pull.blob(digest, None);
        match found(self.reached, self.http, blob).await {
            Ok(config) => {
                let config = config.ok_or_else(|| Failure::missing("repository", wire::CONFIG))?;
                dated.created = wire::created(self.reached.reading.parse, &config)
                    .map_err(|error| Failure::read("repository", &error))?;
            }
            Err(stopped) if stopped.error.reason() == Kind::Redirected => {
                let origin = stopped.error.origin().unwrap_or(UNPARSED);
                dated.redirected = Some(origin.to_owned());
            }
            Err(stopped) => return Err(self.failed(&stopped, wire::CONFIG)),
        }
        Ok(())
    }
}

impl Manifested {
    /// What `manifest` says: its own annotation or its first image's, else
    /// where to read on.
    fn of(manifest: &Manifest) -> Result<Self, Failure> {
        let index = match manifest {
            Manifest::Index(index) => Some(index),
            _ => None,
        };
        let config = match manifest {
            Manifest::Image(image) => Some(image.config().digest()),
            _ => None,
        };
        let image = index.and_then(|index| index.images().next());
        wire::annotated(manifest.annotations())
            .or_else(|| wire::annotated(image?.annotations()))
            .map(Self::Created)
            .or_else(|| Some(Self::Platform(image?.digest().clone())))
            .or_else(|| config.cloned().map(Self::Config))
            .ok_or_else(imageless)
    }
}

/// Why a manifest that names no image is not read.
fn imageless() -> Failure {
    Failure::read(
        "repository",
        &SourceError::Unreadable {
            what: wire::MANIFEST,
            reason: "it names no image: neither a platform's manifest nor a config".to_owned(),
        },
    )
}
