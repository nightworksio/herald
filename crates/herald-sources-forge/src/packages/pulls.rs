//! A repository's container images, each named by the source and read
//! through its registry with an anonymous pull token, so a public image
//! needs no token (ADR-0035).

use std::collections::BTreeSet;

use herald_core::{Cursor, Identity, Visibility};
use herald_kinds::Unpolled;
use herald_ports::{DynHttp, Erased};
use herald_wire::oci::{Failure, Reached, Repository};
use jiff::Timestamp;

use super::{Asking, Found, Packaged, container};
use crate::options::{CONTAINER, image_name};

/// The registry whose host is `registry`, read with no credential.
pub(super) fn reached(registry: &str) -> Reached {
    Reached::public(&format!("https://{registry}"))
}

/// Why reading the image `name` failed, as `failure` says.
fn unpolled(name: &str, failure: Failure) -> Unpolled {
    if failure.refused() {
        Unpolled::Unreadable(format!(
            "the registry refuses {name} an anonymous pull, as it does an image that is not public or does not exist; read a private image with packages_through = \"api\" and a token that may read packages"
        ))
    } else if failure.unreachable {
        Unpolled::Unreachable(failure.why)
    } else {
        Unpolled::Unreadable(failure.why)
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
        let reached = reached(registry);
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
                .map_err(|failure| unpolled(&name, failure))?;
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
