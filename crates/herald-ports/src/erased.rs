use std::future::Future;
use std::pin::Pin;

use herald_core::Algorithm;
use herald_core::{Entry, Key, Marker};
use lunarlight_secret::Secret;

use crate::crypto::{CryptoError, Sealing, Signer, Verifier};
use crate::markers::{MarkedThread, Markers, MarkersError};

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`Signer`] as a trait object: every `Signer` is one.
pub trait DynSigner: Sync {
    /// The signature of `message` by `key` under `algorithm`.
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret<String>,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// The public half of `key` under `algorithm`.
    fn public_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret<String>,
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// `plain` sealed under `key` as `sealing` says.
    fn seal_boxed<'a>(
        &'a self,
        key: &'a Secret<String>,
        sealing: Sealing<'a>,
        plain: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// `length` bytes from the host's secure random generator.
    fn random_boxed(&self, length: usize) -> Boxed<'_, Option<Vec<u8>>>;

    /// `sealed` opened under `key` as `sealing` says.
    fn open_boxed<'a>(
        &'a self,
        key: &'a Secret<String>,
        sealing: Sealing<'a>,
        sealed: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;
}

impl<G: Signer> DynSigner for G {
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret<String>,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.sign(algorithm, key, message))
    }

    fn public_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret<String>,
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.public(algorithm, key))
    }

    fn seal_boxed<'a>(
        &'a self,
        key: &'a Secret<String>,
        sealing: Sealing<'a>,
        plain: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.seal(key, sealing, plain))
    }

    fn random_boxed(&self, length: usize) -> Boxed<'_, Option<Vec<u8>>> {
        Box::pin(self.random(length))
    }

    fn open_boxed<'a>(
        &'a self,
        key: &'a Secret<String>,
        sealing: Sealing<'a>,
        sealed: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.open(key, sealing, sealed))
    }
}

/// [`Verifier`] as a trait object: every `Verifier` is one.
pub trait DynVerifier: Sync {
    /// Whether `signature` is `key`'s signature of `message` under
    /// `algorithm`.
    fn verify_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a [u8],
        message: &'a [u8],
        signature: &'a [u8],
    ) -> Boxed<'a, bool>;
}

impl<V: Verifier> DynVerifier for V {
    fn verify_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a [u8],
        message: &'a [u8],
        signature: &'a [u8],
    ) -> Boxed<'a, bool> {
        Box::pin(self.verify(algorithm, key, message, signature))
    }
}

/// [`Markers`] as a trait object: every `Markers` is one.
pub trait DynMarkers: Sync {
    /// The ledger entry for `key` made by herald's own post carrying
    /// `marker`.
    fn entry_boxed<'a>(
        &'a self,
        key: &'a Key,
        marker: &'a Marker,
    ) -> Boxed<'a, Result<Option<Entry>, MarkersError>>;

    /// The threads opened from herald's own recent posts carrying `route`.
    fn threads_boxed<'a>(
        &'a self,
        route: &'a Marker,
    ) -> Boxed<'a, Result<Vec<MarkedThread>, MarkersError>>;
}

impl<M: Markers> DynMarkers for M {
    fn entry_boxed<'a>(
        &'a self,
        key: &'a Key,
        marker: &'a Marker,
    ) -> Boxed<'a, Result<Option<Entry>, MarkersError>> {
        Box::pin(self.entry(key, marker))
    }

    fn threads_boxed<'a>(
        &'a self,
        route: &'a Marker,
    ) -> Boxed<'a, Result<Vec<MarkedThread>, MarkersError>> {
        Box::pin(self.threads(route))
    }
}

/// A trait object's port, as code generic over the port takes it.
#[derive(Clone, Copy)]
pub struct Erased<'a, T: ?Sized>(pub &'a T);

impl Signer for Erased<'_, dyn DynSigner + '_> {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.sign_boxed(algorithm, key, message).await
    }

    async fn public(
        &self,
        algorithm: Algorithm,
        key: &Secret<String>,
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.public_boxed(algorithm, key).await
    }

    async fn seal(
        &self,
        key: &Secret<String>,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.seal_boxed(key, sealing, plain).await
    }

    async fn random(&self, length: usize) -> Option<Vec<u8>> {
        self.0.random_boxed(length).await
    }

    async fn open(
        &self,
        key: &Secret<String>,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.open_boxed(key, sealing, sealed).await
    }
}

impl Verifier for Erased<'_, dyn DynVerifier + '_> {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: &[u8],
        message: &[u8],
        signature: &[u8],
    ) -> bool {
        self.0
            .verify_boxed(algorithm, key, message, signature)
            .await
    }
}

impl Markers for Erased<'_, dyn DynMarkers + '_> {
    async fn entry(&self, key: &Key, marker: &Marker) -> Result<Option<Entry>, MarkersError> {
        self.0.entry_boxed(key, marker).await
    }

    async fn threads(&self, route: &Marker) -> Result<Vec<MarkedThread>, MarkersError> {
        self.0.threads_boxed(route).await
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::unused_async_trait_impl,
        reason = "a fake answers at once, and is written as the async trait it fakes"
    )]

    use super::*;

    struct Reversed;

    impl Signer for Reversed {
        async fn sign(
            &self,
            _: Algorithm,
            key: &Secret<String>,
            message: &[u8],
        ) -> Result<Vec<u8>, CryptoError> {
            if key.expose().is_empty() {
                return Err(CryptoError::BadKey {
                    name: key.name().unwrap_or_default().to_owned(),
                });
            }
            Ok(message.iter().rev().copied().collect())
        }

        async fn public(&self, _: Algorithm, key: &Secret<String>) -> Result<Vec<u8>, CryptoError> {
            Ok(key.expose().as_bytes().to_vec())
        }
    }

    struct Drawing;

    impl Signer for Drawing {
        async fn sign(
            &self,
            _: Algorithm,
            _: &Secret<String>,
            _: &[u8],
        ) -> Result<Vec<u8>, CryptoError> {
            Ok(Vec::new())
        }

        async fn public(&self, _: Algorithm, _: &Secret<String>) -> Result<Vec<u8>, CryptoError> {
            Ok(Vec::new())
        }

        async fn random(&self, length: usize) -> Option<Vec<u8>> {
            Some((0..length).filter_map(|at| u8::try_from(at).ok()).collect())
        }
    }

    struct Found;

    impl Markers for Found {
        async fn entry(&self, key: &Key, _: &Marker) -> Result<Option<Entry>, MarkersError> {
            Ok(Some(Entry::new(*key)))
        }

        async fn threads(&self, _: &Marker) -> Result<Vec<MarkedThread>, MarkersError> {
            Ok(vec![MarkedThread {
                thread: "7".to_owned(),
                opened: jiff::Timestamp::UNIX_EPOCH,
                archived: false,
                locked: true,
            }])
        }
    }

    #[test]
    fn erased_markers_read_what_the_markers_they_erase_read() {
        let markers: &dyn DynMarkers = &Found;
        let key = Key::derive(
            &herald_core::RouteId::new("route"),
            &herald_core::Identity::new("event"),
        );
        let marker = Marker::of(&[1]);
        assert_eq!(
            pollster::block_on(Erased(markers).entry(&key, &marker)),
            Ok(Some(Entry::new(key)))
        );
        assert_eq!(
            pollster::block_on(Erased(markers).threads(&marker)),
            Ok(vec![MarkedThread {
                thread: "7".to_owned(),
                opened: jiff::Timestamp::UNIX_EPOCH,
                archived: false,
                locked: true,
            }])
        );
    }

    struct Matching;

    impl Verifier for Matching {
        async fn verify(
            &self,
            algorithm: Algorithm,
            key: &[u8],
            message: &[u8],
            signature: &[u8],
        ) -> bool {
            algorithm == Algorithm::Ed25519 && [key, message].concat() == signature
        }
    }

    #[test]
    fn an_erased_verifier_answers_as_the_verifier_it_erases() {
        let verifier: &dyn DynVerifier = &Matching;
        assert!(pollster::block_on(Erased(verifier).verify(
            Algorithm::Ed25519,
            b"k",
            b"m",
            b"km"
        )));
        assert!(!pollster::block_on(Erased(verifier).verify(
            Algorithm::Ed25519,
            b"k",
            b"m",
            b"mk"
        )));
        assert!(!pollster::block_on(Erased(verifier).verify(
            Algorithm::HmacSha256,
            b"k",
            b"m",
            b"km"
        )));
    }

    const SEALING: Sealing<'static> = Sealing {
        purpose: "purpose",
        bound: b"bound",
    };

    #[test]
    fn an_erased_port_answers_as_the_port_it_erases() {
        let signer: &dyn DynSigner = &Reversed;
        let key = Secret::named("K", "k");
        assert_eq!(
            pollster::block_on(Erased(signer).sign(Algorithm::Ed25519, &key, b"abc")),
            Ok(b"cba".to_vec())
        );
        assert_eq!(
            pollster::block_on(Erased(signer).public(Algorithm::Ed25519, &key)),
            Ok(b"k".to_vec())
        );
        assert_eq!(
            pollster::block_on(Erased(signer).sign(
                Algorithm::Ed25519,
                &Secret::named("E", ""),
                b"x"
            )),
            Err(CryptoError::BadKey {
                name: "E".to_owned()
            })
        );
        assert_eq!(pollster::block_on(Erased(signer).random(3)), None);
        let drawing: &dyn DynSigner = &Drawing;
        assert_eq!(
            pollster::block_on(Erased(drawing).random(3)),
            Some(vec![0, 1, 2])
        );
        assert_eq!(
            pollster::block_on(Erased(drawing).sign(Algorithm::Ed25519, &key, b"x")),
            Ok(Vec::new())
        );
        assert_eq!(
            pollster::block_on(Erased(drawing).public(Algorithm::Ed25519, &key)),
            Ok(Vec::new())
        );
        assert_eq!(
            pollster::block_on(Erased(signer).seal(&key, SEALING, b"abc")),
            Err(CryptoError::Unsealable {
                name: "K".to_owned(),
            })
        );
        assert_eq!(
            pollster::block_on(Erased(signer).open(&key, SEALING, b"abc")),
            Err(CryptoError::Unsealed {
                name: "K".to_owned(),
            })
        );
        assert_eq!(
            CryptoError::Unsealable {
                name: "K".to_owned()
            }
            .to_string(),
            "nothing can be sealed under the secret K on this host"
        );
        assert_eq!(
            CryptoError::Unsealed {
                name: "K".to_owned()
            }
            .to_string(),
            "what was sealed under the secret K cannot be opened: it was sealed under another key, or changed since"
        );
    }
}
