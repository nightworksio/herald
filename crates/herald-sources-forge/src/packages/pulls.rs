//! A repository's container images, each named by the source and read
//! through its registry: on ghcr.io with the source's token where it has
//! one, so a job's `GITHUB_TOKEN` reads a private image its repository
//! may read, and with an anonymous pull token otherwise, so a public image
//! needs no token (ADR-0035).

use std::collections::BTreeSet;

use herald_core::{Cursor, Identity, Visibility};
use herald_kinds::Unpolled;
use herald_ports::{DynHttp, Erased};
use herald_wire::oci::{Failure, GHCR, Reached, Repository};
use jiff::Timestamp;

use super::{Asking, Found, Packaged, container};
use crate::Token;
use crate::options::{CONTAINER, image_name};

/// The username sent beside the source's token to ghcr.io's token
/// service, which reads the token alone.
const USERNAME: &str = "herald";

/// The registry whose host is `registry`, asked with `token` where it is
/// ghcr.io, and with no credential otherwise.
pub(super) fn reached(registry: &str, token: Option<&Token>) -> Reached {
    let credentials = token
        .filter(|_| registry.eq_ignore_ascii_case(GHCR))
        .and_then(Token::held)
        .map(|secret| (USERNAME.to_owned(), secret));
    Reached::naming(&format!("https://{registry}"), credentials)
}

/// Why reading the image `name` failed, as `failure` says, where the
/// registry was asked with a token or `anonymous`ly.
fn unpolled(name: &str, anonymous: bool, failure: Failure) -> Unpolled {
    if failure.refused() && anonymous {
        Unpolled::unread(Failure {
            why: format!(
                "the registry refuses {name} an anonymous pull, as it does an image that is not public or does not exist; give token where it is a private image on ghcr.io, or read it with packages_through = \"api\" and a token that may read packages"
            ),
            ..failure
        })
    } else if failure.refused() {
        Unpolled::unread(Failure {
            why: format!(
                "ghcr.io refuses {name} a pull with the source's token, as it does an image the token may not read or that does not exist; give a token that may read it, such as a job's GITHUB_TOKEN with packages: read in a repository the package grants read access"
            ),
            ..failure
        })
    } else {
        Unpolled::unread(failure)
    }
}

impl Asking<'_> {
    /// The versions of the images the source names, `login`'s, each tag
    /// its cursor has seen remembered unread and each of the newest page of
    /// the rest read, asked through `http` since `cursor` in the round at
    /// `now`.
    pub(super) async fn pulled(
        &self,
        http: &Erased<'_, dyn DynHttp + '_>,
        login: &str,
        (cursor, now): (Option<&Cursor>, Timestamp),
        found: &mut Packaged,
    ) -> Result<Vec<Found>, Unpolled> {
        let Some(registry) = self.packaging.registry.as_deref() else {
            return Ok(Vec::new());
        };
        let owner = login.to_ascii_lowercase();
        if owner.contains('/') || !image_name(&owner) {
            return Err(Unpolled::Unreadable(format!(
                "{} names the owner \"{login}\", which no image's path begins with",
                self.origin.forge().api().repository
            )));
        }
        let reached = Reached {
            most_tags: self.packaging.most_tags.get(),
            ..reached(registry, self.token)
        };
        let anonymous = reached.credentials.is_none();
        let page = self.origin.reading().page;
        let seen: BTreeSet<&Identity> = cursor.iter().flat_map(|cursor| &cursor.seen).collect();
        let mut versions = Vec::new();
        for image in &self.packaging.pulled {
            let identity = |tag: &str| container(registry, (owner.as_str(), image.as_str()), tag);
            let unseen = |tag: &str| !self.packaging.moves(tag) && !seen.contains(&identity(tag));
            let name = format!("{owner}/{image}");
            let repository = Repository {
                reached: &reached,
                name: &name,
            };
            let read = repository
                .pulled(http.0, &unseen, page, now)
                .await
                .map_err(|failure| unpolled(&name, anonymous, failure))?;
            for tag in read.tags.iter().filter(|tag| !self.packaging.moves(tag)) {
                match read.dated.iter().find(|(dated, _)| dated == tag) {
                    Some((_, published)) => versions.push(Found {
                        identity: identity(tag),
                        package: image.clone(),
                        kind: CONTAINER.to_owned(),
                        version: tag.clone(),
                        url: None,
                        published: *published,
                        visibility: Visibility::Public,
                    }),
                    None => found.unread.push(identity(tag)),
                }
            }
        }
        Ok(versions)
    }
}
