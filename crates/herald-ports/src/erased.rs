use std::future::Future;
use std::pin::Pin;

use herald_core::{Entry, Key, Marker};

use jiff::Timestamp;

use crate::clock::Clock;
use herald_core::Algorithm;

use crate::crypto::{CryptoError, Sealing, Signer, Verifier};
use crate::http::{Http, HttpError, Request, Response};
use crate::kv::{Kv, KvError, Pair, Stamped, Versionstamp};
use crate::markers::{MarkedThread, Markers, MarkersError};
use crate::secret::{Secret, SecretError, Secrets};
use crate::sql::{Changed, Sql, SqlError, Statement};
use crate::timer::Timer;

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// [`Http`] as a trait object: every `Http` is one.
pub trait DynHttp: Sync {
    /// The response to `request`.
    fn send_boxed(&self, request: Request) -> Boxed<'_, Result<Response, HttpError>>;
}

impl<H: Http> DynHttp for H {
    fn send_boxed(&self, request: Request) -> Boxed<'_, Result<Response, HttpError>> {
        Box::pin(self.send(request))
    }
}

/// [`Timer`] as a trait object: every `Timer` is one.
pub trait DynTimer: Sync {
    /// Completes once `duration` has passed.
    fn sleep_boxed(&self, duration: std::time::Duration) -> Boxed<'_, ()>;
}

impl<T: Timer> DynTimer for T {
    fn sleep_boxed(&self, duration: std::time::Duration) -> Boxed<'_, ()> {
        Box::pin(self.sleep(duration))
    }
}

/// [`Signer`] as a trait object: every `Signer` is one.
pub trait DynSigner: Sync {
    /// The signature of `message` by `key` under `algorithm`.
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// The public half of `key` under `algorithm`.
    fn public_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret,
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// `plain` sealed under `key` as `sealing` says.
    fn seal_boxed<'a>(
        &'a self,
        key: &'a Secret,
        sealing: Sealing<'a>,
        plain: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;

    /// `length` bytes from the host's secure random generator.
    fn random_boxed(&self, length: usize) -> Boxed<'_, Option<Vec<u8>>>;

    /// `sealed` opened under `key` as `sealing` says.
    fn open_boxed<'a>(
        &'a self,
        key: &'a Secret,
        sealing: Sealing<'a>,
        sealed: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>>;
}

impl<G: Signer> DynSigner for G {
    fn sign_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret,
        message: &'a [u8],
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.sign(algorithm, key, message))
    }

    fn public_boxed<'a>(
        &'a self,
        algorithm: Algorithm,
        key: &'a Secret,
    ) -> Boxed<'a, Result<Vec<u8>, CryptoError>> {
        Box::pin(self.public(algorithm, key))
    }

    fn seal_boxed<'a>(
        &'a self,
        key: &'a Secret,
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
        key: &'a Secret,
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

/// [`Secrets`] as a trait object: every `Secrets` is one.
pub trait DynSecrets: Sync {
    /// The secret named `name`.
    fn secret_boxed<'a>(&'a self, name: &'a str) -> Boxed<'a, Result<Secret, SecretError>>;
}

impl<S: Secrets> DynSecrets for S {
    fn secret_boxed<'a>(&'a self, name: &'a str) -> Boxed<'a, Result<Secret, SecretError>> {
        Box::pin(self.secret(name))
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

/// [`Sql`] as a trait object: every `Sql` is one.
pub trait DynSql: Sync {
    /// Runs `statements` in one transaction, all or none, and answers each.
    fn transaction_boxed(
        &self,
        statements: Vec<Statement>,
    ) -> Boxed<'_, Result<Vec<Changed>, SqlError>>;
}

impl<S: Sql> DynSql for S {
    fn transaction_boxed(
        &self,
        statements: Vec<Statement>,
    ) -> Boxed<'_, Result<Vec<Changed>, SqlError>> {
        Box::pin(self.transaction(statements))
    }
}

/// [`Kv`] as a trait object: every `Kv` is one.
pub trait DynKv: Sync {
    /// The value at `key`, and its versionstamp.
    fn get_boxed<'a>(&'a self, key: &'a [String]) -> Boxed<'a, Result<Option<Stamped>, KvError>>;

    /// Sets `key` to `value` if its versionstamp is `expected`.
    fn set_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Boxed<'a, Result<Option<Versionstamp>, KvError>>;

    /// Deletes `key` if its versionstamp is `expected`.
    fn delete_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        expected: Versionstamp,
    ) -> Boxed<'a, Result<bool, KvError>>;

    /// Every key under `prefix`, with its value.
    fn list_boxed<'a>(&'a self, prefix: &'a [String]) -> Boxed<'a, Result<Vec<Pair>, KvError>>;
}

impl<K: Kv> DynKv for K {
    fn get_boxed<'a>(&'a self, key: &'a [String]) -> Boxed<'a, Result<Option<Stamped>, KvError>> {
        Box::pin(self.get(key))
    }

    fn set_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Boxed<'a, Result<Option<Versionstamp>, KvError>> {
        Box::pin(self.set_if(key, value, expected))
    }

    fn delete_if_boxed<'a>(
        &'a self,
        key: &'a [String],
        expected: Versionstamp,
    ) -> Boxed<'a, Result<bool, KvError>> {
        Box::pin(self.delete_if(key, expected))
    }

    fn list_boxed<'a>(&'a self, prefix: &'a [String]) -> Boxed<'a, Result<Vec<Pair>, KvError>> {
        Box::pin(self.list(prefix))
    }
}

/// A port a host offers, owned as a trait object, as code generic over the
/// port takes it.
pub struct Owned<T: ?Sized>(pub Box<T>);

impl<T: ?Sized> Owned<T> {
    /// `port`, owned.
    #[must_use]
    pub fn new(port: Box<T>) -> Self {
        Self(port)
    }
}

impl Http for Owned<dyn DynHttp + Send + '_> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.0.send_boxed(request)
    }
}

impl Sql for Owned<dyn DynSql + '_> {
    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Changed>, SqlError>> + Send {
        self.0.transaction_boxed(statements)
    }
}

impl Kv for Owned<dyn DynKv + '_> {
    async fn get(&self, key: &[String]) -> Result<Option<Stamped>, KvError> {
        self.0.get_boxed(key).await
    }

    async fn set_if(
        &self,
        key: &[String],
        value: Vec<u8>,
        expected: Option<Versionstamp>,
    ) -> Result<Option<Versionstamp>, KvError> {
        self.0.set_if_boxed(key, value, expected).await
    }

    async fn delete_if(&self, key: &[String], expected: Versionstamp) -> Result<bool, KvError> {
        self.0.delete_if_boxed(key, expected).await
    }

    async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, KvError> {
        self.0.list_boxed(prefix).await
    }
}

impl Clock for Owned<dyn Clock + '_> {
    fn now(&self) -> Timestamp {
        self.0.now()
    }
}

/// A trait object's port, as code generic over the port takes it.
#[derive(Clone, Copy)]
pub struct Erased<'a, T: ?Sized>(pub &'a T);

impl Http for Erased<'_, dyn DynHttp + '_> {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.0.send_boxed(request)
    }
}

impl Timer for Erased<'_, dyn DynTimer + '_> {
    fn sleep(&self, duration: std::time::Duration) -> impl Future<Output = ()> + Send {
        self.0.sleep_boxed(duration)
    }
}

impl Signer for Erased<'_, dyn DynSigner + '_> {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: &Secret,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        self.0.sign_boxed(algorithm, key, message).await
    }

    async fn public(&self, algorithm: Algorithm, key: &Secret) -> Result<Vec<u8>, CryptoError> {
        self.0.public_boxed(algorithm, key).await
    }

    async fn seal(
        &self,
        key: &Secret,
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
        key: &Secret,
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

impl Secrets for Erased<'_, dyn DynSecrets + '_> {
    async fn secret(&self, name: &str) -> Result<Secret, SecretError> {
        self.0.secret_boxed(name).await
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

    struct Echo;

    impl Http for Echo {
        async fn send(&self, request: Request) -> Result<Response, HttpError> {
            Ok(Response {
                status: 200,
                headers: Vec::new(),
                body: request.url.expose().into_bytes(),
            })
        }
    }

    struct Reversed;

    impl Signer for Reversed {
        async fn sign(
            &self,
            _: Algorithm,
            key: &Secret,
            message: &[u8],
        ) -> Result<Vec<u8>, CryptoError> {
            if key.expose().is_empty() {
                return Err(CryptoError::BadKey {
                    name: key.name().to_owned(),
                });
            }
            Ok(message.iter().rev().copied().collect())
        }

        async fn public(&self, _: Algorithm, key: &Secret) -> Result<Vec<u8>, CryptoError> {
            Ok(key.expose().as_bytes().to_vec())
        }
    }

    struct Drawing;

    impl Signer for Drawing {
        async fn sign(&self, _: Algorithm, _: &Secret, _: &[u8]) -> Result<Vec<u8>, CryptoError> {
            Ok(Vec::new())
        }

        async fn public(&self, _: Algorithm, _: &Secret) -> Result<Vec<u8>, CryptoError> {
            Ok(Vec::new())
        }

        async fn random(&self, length: usize) -> Option<Vec<u8>> {
            Some((0..length).filter_map(|at| u8::try_from(at).ok()).collect())
        }
    }

    struct Named;

    impl Secrets for Named {
        async fn secret(&self, name: &str) -> Result<Secret, SecretError> {
            if name.is_empty() {
                return Err(SecretError::Missing {
                    name: name.to_owned(),
                });
            }
            Ok(Secret::new(name, "value"))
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

    struct Shelf;

    impl Kv for Shelf {
        async fn get(&self, key: &[String]) -> Result<Option<Stamped>, KvError> {
            Ok(Some(Stamped {
                value: key.concat().into_bytes(),
                versionstamp: Versionstamp("v1".to_owned()),
            }))
        }

        async fn set_if(
            &self,
            _: &[String],
            value: Vec<u8>,
            _: Option<Versionstamp>,
        ) -> Result<Option<Versionstamp>, KvError> {
            Ok(Some(Versionstamp(String::from_utf8(value).unwrap())))
        }

        async fn delete_if(&self, _: &[String], expected: Versionstamp) -> Result<bool, KvError> {
            Ok(expected.0 == "v1")
        }

        async fn list(&self, prefix: &[String]) -> Result<Vec<Pair>, KvError> {
            Ok(vec![Pair {
                key: prefix.to_vec(),
                value: b"listed".to_vec(),
            }])
        }
    }

    struct Stopped;

    impl Clock for Stopped {
        fn now(&self) -> Timestamp {
            Timestamp::from_second(1_700_000_000).unwrap()
        }
    }

    struct Counted;

    impl Sql for Counted {
        async fn transaction(&self, statements: Vec<Statement>) -> Result<Vec<Changed>, SqlError> {
            Ok(statements
                .iter()
                .map(|statement| Changed {
                    rows: vec![vec![crate::sql::Value::Text(statement.sql.clone())]],
                    changed: 1,
                })
                .collect())
        }
    }

    #[test]
    fn an_owned_port_answers_as_the_port_it_owns() {
        let kv: Owned<dyn DynKv> = Owned::new(Box::new(Shelf));
        let key = ["a".to_owned(), "b".to_owned()];
        assert_eq!(
            pollster::block_on(kv.get(&key)),
            Ok(Some(Stamped {
                value: b"ab".to_vec(),
                versionstamp: Versionstamp("v1".to_owned()),
            }))
        );
        assert_eq!(
            pollster::block_on(kv.set_if(&key, b"v2".to_vec(), None)),
            Ok(Some(Versionstamp("v2".to_owned())))
        );
        assert_eq!(
            pollster::block_on(kv.delete_if(&key, Versionstamp("v1".to_owned()))),
            Ok(true)
        );
        assert_eq!(
            pollster::block_on(kv.delete_if(&key, Versionstamp("v0".to_owned()))),
            Ok(false)
        );
        assert_eq!(
            pollster::block_on(kv.list(&key)),
            Ok(vec![Pair {
                key: key.to_vec(),
                value: b"listed".to_vec(),
            }])
        );
        let clock: Owned<dyn Clock> = Owned::new(Box::new(Stopped));
        assert_eq!(clock.now(), Timestamp::from_second(1_700_000_000).unwrap());
        let sql: Owned<dyn DynSql> = Owned::new(Box::new(Counted));
        assert_eq!(
            pollster::block_on(sql.transaction(vec![Statement::change(
                "DELETE",
                vec![crate::sql::Value::Null]
            )])),
            Ok(vec![Changed {
                rows: vec![vec![crate::sql::Value::Text("DELETE".to_owned())]],
                changed: 1,
            }])
        );
        let http: Owned<dyn DynHttp + Send> = Owned::new(Box::new(Echo));
        let answered = pollster::block_on(http.send(Request::new(
            crate::http::Method::Get,
            crate::secret::SecretText::plain("https://example.org/owned"),
        )))
        .unwrap();
        assert_eq!(answered.body, b"https://example.org/owned");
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

    #[test]
    fn erased_secrets_read_as_the_secrets_they_erase() {
        let secrets: &dyn DynSecrets = &Named;
        assert_eq!(
            pollster::block_on(secrets.secret_boxed("K")),
            Ok(Secret::new("K", "value"))
        );
        assert_eq!(
            pollster::block_on(secrets.secret_boxed("")),
            Err(SecretError::Missing {
                name: String::new()
            })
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

    /// A timer that keeps each wait asked of it.
    #[derive(Default)]
    struct Waits(std::sync::Mutex<Vec<std::time::Duration>>);

    impl Timer for Waits {
        async fn sleep(&self, duration: std::time::Duration) {
            self.0.lock().unwrap().push(duration);
        }
    }

    #[test]
    fn an_erased_timer_waits_as_the_timer_it_erases() {
        let waits = Waits::default();
        let timer: &dyn DynTimer = &waits;
        pollster::block_on(timer.sleep_boxed(std::time::Duration::from_secs(2)));
        assert_eq!(
            *waits.0.lock().unwrap(),
            [std::time::Duration::from_secs(2)]
        );
    }

    #[test]
    fn an_erased_port_answers_as_the_port_it_erases() {
        let http: &dyn DynHttp = &Echo;
        let request = Request::new(
            crate::http::Method::Get,
            crate::secret::SecretText::plain("https://example.org/a"),
        );
        let answered = pollster::block_on(Erased(http).send(request)).unwrap();
        assert_eq!(answered.body, b"https://example.org/a");
        let signer: &dyn DynSigner = &Reversed;
        let key = Secret::new("K", "k");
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
                &Secret::new("E", ""),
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
