use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use herald_core::{Address, FilterKey, RouteId, SourceName};
use jiff::SignedDuration;

use crate::{Http, HttpError, Method, Request, Response};
use lunarlight_clock::Clock;

/// What a run heard as it went, for its log's `debug` lines, known to
/// every clone: each request it sent, each route that passed over an event
/// of a public repository, and each kind of record its store read and
/// wrote (ADR-0089). A deaf one hears nothing.
#[derive(Clone, Default)]
pub struct Heard(Option<Arc<Hearing>>);

struct Hearing {
    clock: Arc<dyn Clock + Send>,
    said: Mutex<Said>,
}

#[derive(Default)]
struct Said {
    noted: Vec<Noted>,
    store: Option<String>,
    records: BTreeMap<String, Touched>,
}

/// One thing a run heard, in the order it heard them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Noted {
    /// A request it sent.
    Request(Requested),
    /// A route that passed over an event of a public repository.
    Passing(Passed),
}

/// A request a run sent: its method, the host it reached and its port
/// where that is not its scheme's, what answered and how long it took. No
/// path or query is kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requested {
    /// The method.
    pub method: Method,
    /// The host, and its port where that is not its scheme's.
    pub authority: String,
    /// The status answered, where an answer came.
    pub status: Option<u16>,
    /// How long it took.
    pub took: SignedDuration,
}

/// A route whose filter passed over an event of a public repository, and
/// the key of the filter that did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passed {
    /// The source the event came from.
    pub source: SourceName,
    /// The event, by its version or its title.
    pub event: String,
    /// The route.
    pub route: RouteId,
    /// The key of its filter that passed over the event.
    pub by: FilterKey,
}

/// How many times a store read and wrote one kind of record: a listing
/// counted as a read, and a removal as a write.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Touched {
    /// Its reads and listings.
    pub reads: usize,
    /// Its writes and removals.
    pub writes: usize,
}

/// What a run's store did since it was last asked: its kind, and each kind
/// of record's reads and writes, by the kind's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    /// The store's kind.
    pub store: String,
    /// Each kind of record's reads and writes.
    pub records: BTreeMap<String, Touched>,
}

impl std::fmt::Debug for Heard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Heard").field(&self.hears()).finish()
    }
}

impl Heard {
    /// One that hears nothing.
    pub const DEAF: Self = Self(None);

    /// One that hears, timing each request by `clock`.
    #[must_use]
    pub fn hearing(clock: impl Clock + Send + 'static) -> Self {
        Self(Some(Arc::new(Hearing {
            clock: Arc::new(clock),
            said: Mutex::default(),
        })))
    }

    /// Whether it hears.
    #[must_use]
    pub const fn hears(&self) -> bool {
        self.0.is_some()
    }

    fn said(&self) -> Option<MutexGuard<'_, Said>> {
        self.0
            .as_ref()
            .map(|hearing| hearing.said.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The answer `http` gives `request`, the request heard: its method,
    /// its host and port, what answered and how long it took.
    ///
    /// # Errors
    ///
    /// The error `http` gives.
    pub async fn sending<H: Http>(
        &self,
        http: &H,
        request: Request,
    ) -> Result<Response, HttpError> {
        let Some(hearing) = &self.0 else {
            return http.send(request).await;
        };
        let method = request.method;
        let authority = Address::parse(&request.url.expose())
            .map(|address| address.authority())
            .unwrap_or_default();
        let started = hearing.clock.now();
        let answered = http.send(request).await;
        let requested = Requested {
            method,
            authority,
            status: answered.as_ref().ok().map(|response| response.status),
            took: hearing.clock.now().duration_since(started),
        };
        if let Some(mut said) = self.said() {
            said.noted.push(Noted::Request(requested));
        }
        answered
    }

    /// `passed` heard.
    pub fn passed(&self, passed: Passed) {
        if let Some(mut said) = self.said() {
            said.noted.push(Noted::Passing(passed));
        }
    }

    /// The store, of the kind `store`, that the reads and writes heard
    /// are of.
    pub fn keeping(&self, store: &str) {
        if let Some(mut said) = self.said() {
            said.store = Some(store.to_owned());
        }
    }

    /// A read or listing of the kind of record `kind` heard.
    pub fn read(&self, kind: &str) {
        if let Some(mut said) = self.said() {
            said.records.entry(kind.to_owned()).or_default().reads += 1;
        }
    }

    /// A write or removal of the kind of record `kind` heard.
    pub fn wrote(&self, kind: &str) {
        if let Some(mut said) = self.said() {
            said.records.entry(kind.to_owned()).or_default().writes += 1;
        }
    }

    /// Everything heard since it was last asked, in the order heard,
    /// taken so it is not heard again.
    #[must_use]
    pub fn noted(&self) -> Vec<Noted> {
        self.said()
            .map(|mut said| std::mem::take(&mut said.noted))
            .unwrap_or_default()
    }

    /// What the store did since it was last asked, taken so it is not
    /// heard again; none where no store was named.
    #[must_use]
    pub fn stored(&self) -> Option<Stored> {
        let mut said = self.said()?;
        let store = said.store.clone()?;
        Some(Stored {
            store,
            records: std::mem::take(&mut said.records),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicI64, Ordering};

    use jiff::Timestamp;

    use super::*;
    use lunarlight_secret::SecretText;

    struct Ticking(AtomicI64);

    impl Clock for Ticking {
        fn now(&self) -> Timestamp {
            Timestamp::from_millisecond(self.0.fetch_add(40, Ordering::Relaxed)).unwrap()
        }
    }

    struct Answering(Option<u16>);

    impl Http for Answering {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
            std::future::ready(self.0.map_or_else(
                || {
                    Err(HttpError::Unreachable {
                        reason: "down".to_owned(),
                    })
                },
                |status| {
                    Ok(Response {
                        status,
                        headers: Vec::new(),
                        body: Vec::new(),
                    })
                },
            ))
        }
    }

    fn request(method: Method, url: &str) -> Request {
        Request::new(method, SecretText::plain(url))
    }

    #[test]
    fn a_hearing_one_keeps_each_request_s_method_host_answer_and_time_and_no_path() {
        let heard = Heard::hearing(Ticking(AtomicI64::new(0)));
        assert!(heard.hears());
        let sent = pollster::block_on(async {
            [
                heard
                    .sending(
                        &Answering(Some(201)),
                        request(Method::Post, "https://user:pw@hooks.example/a/b?q=1"),
                    )
                    .await
                    .map(|response| response.status),
                heard
                    .sending(
                        &Answering(None),
                        request(Method::Get, "http://forge.example:8080/x"),
                    )
                    .await
                    .map(|response| response.status),
            ]
        });
        assert_eq!(sent[0], Ok(201));
        assert!(sent[1].is_err());
        let requested = |method, authority: &str, status| {
            Noted::Request(Requested {
                method,
                authority: authority.to_owned(),
                status,
                took: SignedDuration::from_millis(40),
            })
        };
        assert_eq!(
            heard.noted(),
            [
                requested(Method::Post, "hooks.example", Some(201)),
                requested(Method::Get, "forge.example:8080", None),
            ]
        );
        assert_eq!(heard.noted(), []);
        let unparsed = pollster::block_on(
            heard.sending(&Answering(Some(204)), request(Method::Get, "not a url")),
        );
        assert!(unparsed.is_ok());
        assert_eq!(heard.noted(), [requested(Method::Get, "", Some(204))]);
    }

    #[test]
    fn a_deaf_one_sends_and_keeps_nothing() {
        let heard = Heard::default();
        assert!(!heard.hears());
        assert!(!Heard::DEAF.hears());
        assert_eq!(format!("{heard:?}"), "Heard(false)");
        let sent = pollster::block_on(heard.sending(
            &Answering(Some(200)),
            request(Method::Get, "https://a.example/"),
        ));
        assert_eq!(sent.map(|response| response.status), Ok(200));
        heard.passed(passed());
        heard.keeping("sqlite");
        heard.read("ledger");
        heard.wrote("ledger");
        assert_eq!(heard.noted(), []);
        assert_eq!(heard.stored(), None);
    }

    fn passed() -> Passed {
        Passed {
            source: SourceName::new("s"),
            event: "v1.0.0".to_owned(),
            route: RouteId::new("r"),
            by: FilterKey::Kinds,
        }
    }

    #[test]
    fn it_keeps_each_passing_in_order_with_the_requests_and_counts_each_record_kind_for_its_store()
    {
        let heard = Heard::hearing(Ticking(AtomicI64::new(0)));
        assert_eq!(format!("{heard:?}"), "Heard(true)");
        heard.read("ledger");
        assert_eq!(heard.stored(), None);
        heard.passed(passed());
        let _ = pollster::block_on(heard.sending(
            &Answering(Some(200)),
            request(Method::Get, "https://a.example/"),
        ));
        heard.passed(passed());
        let noted = heard.noted();
        assert_eq!(noted.len(), 3);
        assert_eq!(noted[0], Noted::Passing(passed()));
        assert!(matches!(noted[1], Noted::Request(_)));
        assert_eq!(noted[2], Noted::Passing(passed()));
        heard.keeping("sqlite");
        heard.read("cursors");
        heard.read("cursors");
        heard.wrote("cursors");
        heard.wrote("ledger");
        let stored = heard.stored().unwrap();
        assert_eq!(stored.store, "sqlite");
        assert_eq!(
            stored.records.into_iter().collect::<Vec<_>>(),
            [
                (
                    "cursors".to_owned(),
                    Touched {
                        reads: 2,
                        writes: 1
                    }
                ),
                (
                    "ledger".to_owned(),
                    Touched {
                        reads: 1,
                        writes: 1
                    }
                ),
            ]
        );
        assert_eq!(
            heard.stored(),
            Some(Stored {
                store: "sqlite".to_owned(),
                records: BTreeMap::new()
            })
        );
    }
}
