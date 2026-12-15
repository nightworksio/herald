//! The status page's links: the key they are signed under, made once and
//! kept in the store, replaced by a command, and each link signed under it
//! for [`LINK_LASTS`] (ADR-0099 decision 6).

use herald_core::LinkKey;
use herald_pages::{LINK_LASTS, Link};
use herald_ports::{LinkKeys, Written, signature, verified};
use jiff::Timestamp;
use lunarlight_crypto::{Algorithm, Signer, Verifier};
use lunarlight_secret::Secret;

/// The name the key goes by as a secret.
pub(crate) const NAME: &str = "the status page's link key";

/// Why no key is made where the host's random generator made none.
const RANDOMLESS: &str =
    "the system's random generator failed, so no key for the status page's links was made";

/// The key `keys` keeps, made from `made` and kept where it keeps none; the
/// key another run made at once where it wrote first.
///
/// # Errors
///
/// The store cannot be read or written, or holds no key and `made` is none.
pub async fn kept_key<L: LinkKeys>(keys: &L, made: Option<String>) -> Result<LinkKey, String> {
    if let Some(kept) = read(keys).await? {
        return Ok(kept);
    }
    let key = LinkKey {
        key: made.ok_or(RANDOMLESS)?,
    };
    match keys.put_link_key(&key, None).await {
        Ok(Written::Written(_)) => Ok(key),
        Ok(Written::Conflict) => read(keys).await?.ok_or_else(|| {
            "the store said a key for the status page's links was kept, then held none".to_owned()
        }),
        Err(error) => Err(format!(
            "the key for the status page's links could not be kept: {error}"
        )),
    }
}

/// The key `keys` keeps, replaced by one made from `made`, so every link
/// signed under the key it replaces no longer opens the page.
///
/// # Errors
///
/// The store cannot be read or written, another run made or replaced the
/// key at once, or `made` is none.
pub async fn replaced_key<L: LinkKeys>(keys: &L, made: Option<String>) -> Result<LinkKey, String> {
    let kept = keys.link_key().await.map_err(|error| unread(&error))?;
    let key = LinkKey {
        key: made.ok_or(RANDOMLESS)?,
    };
    match keys
        .put_link_key(&key, kept.map(|kept| kept.version))
        .await
    {
        Ok(Written::Written(_)) => Ok(key),
        Ok(Written::Conflict) => Err(
            "another run made or replaced the key for the status page's links at once; run this again"
                .to_owned(),
        ),
        Err(error) => Err(format!(
            "the key for the status page's links could not be replaced: {error}"
        )),
    }
}

/// A link signed under `key` at `now`, ending [`LINK_LASTS`] later, to the
/// second its query names.
///
/// # Errors
///
/// The host cannot sign with it.
pub async fn signed_link<G: Signer>(
    signer: &G,
    key: &LinkKey,
    now: Timestamp,
) -> Result<Link, String> {
    let until = now
        .checked_add(LINK_LASTS)
        .and_then(|until| Timestamp::from_second(until.as_second()))
        .map_err(|error| format!("a link made now cannot end: {error}"))?;
    let signature = signature(
        signer,
        Algorithm::HmacSha256,
        &Secret::named(NAME, key.key.clone()),
        &Link::signed(until),
    )
    .await
    .map_err(|error| format!("the status page's link could not be signed: {error}"))?;
    Ok(Link { until, signature })
}

/// Whether `link` opens the page at `now`: it has not ended, ends no later
/// than [`LINK_LASTS`] from `now`, and is signed under `key`.
pub async fn opens<V: Verifier>(verifier: &V, key: &LinkKey, link: &Link, now: Timestamp) -> bool {
    link.fresh(now, LINK_LASTS)
        && verified(
            verifier,
            Algorithm::HmacSha256,
            key.key.as_bytes(),
            &Link::signed(link.until),
            &link.signature,
        )
        .await
}

/// The key `keys` keeps, where it keeps one.
async fn read<L: LinkKeys>(keys: &L) -> Result<Option<LinkKey>, String> {
    Ok(keys
        .link_key()
        .await
        .map_err(|error| unread(&error))?
        .map(|kept| kept.value))
}

/// Why the key could not be read.
pub(crate) fn unread(error: &herald_ports::StoreError) -> String {
    format!("the key for the status page's links could not be read: {error}")
}
