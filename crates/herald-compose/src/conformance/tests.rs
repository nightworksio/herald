use std::borrow::Cow;
use std::future::{Future, ready};
use std::sync::atomic::{AtomicU64, Ordering};

use herald_kinds::{KvAt, SqlAt};
use herald_ports::{Base, out_of_reach};
use herald_testing::{FakeClock, FakeKv, FakeSecrets, FakeSigner, FakeVerifier, ScriptedSql};
use lunarlight_crypto::{
    CryptoError, PrivateKey, PublicKey, Sealer, Sealing, SharedKey, Signer, SigningKey, Verifier,
    VerifyingKey,
};
use lunarlight_http::{Http, HttpError, Request, Response};
use lunarlight_rand::{Random, RandomError};
use lunarlight_secret::Secret;

use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    Conforming,
    MissesTheVariable,
    ReadsAnEmptyVariable,
    ReadsAnUnsetVariable,
    MissesTheSecret,
    HoldsAnUnsetSecret,
    RepeatsItsNonce,
    GivesNoNonce,
    IsBehind,
    RefusesToSign,
    VerifiesEverything,
    VerifiesNothing,
    ReachesNothing,
}

#[derive(Clone)]
struct Unsent;

impl Http for Unsent {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Err(out_of_reach(&request.url)))
    }
}

#[derive(Clone)]
struct Signing(Fault);

impl Signer for Signing {
    async fn sign(
        &self,
        algorithm: Algorithm,
        key: SigningKey<'_>,
        message: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        if self.0 == Fault::RefusesToSign {
            return Err(CryptoError::Refused {
                name: key.name().map(str::to_owned),
            });
        }
        FakeSigner.sign(algorithm, key, message).await
    }

    async fn public(&self, key: &PrivateKey) -> Result<PublicKey, CryptoError> {
        FakeSigner.public(key).await
    }
}

impl Sealer for Signing {
    async fn seal(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        plain: &[u8],
    ) -> Result<Vec<u8>, CryptoError> {
        FakeSigner.seal(key, sealing, plain).await
    }

    async fn open(
        &self,
        key: &SharedKey,
        sealing: Sealing<'_>,
        sealed: &[u8],
    ) -> Result<Secret<Vec<u8>>, CryptoError> {
        FakeSigner.open(key, sealing, sealed).await
    }
}

impl Random for Signing {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
        FakeSigner.fill(bytes)
    }
}

impl Verifier for Signing {
    async fn verify(
        &self,
        algorithm: Algorithm,
        key: VerifyingKey<'_>,
        message: &[u8],
        signature: &[u8],
    ) -> Result<bool, CryptoError> {
        match self.0 {
            Fault::VerifiesEverything => Ok(true),
            Fault::VerifiesNothing => Ok(false),
            _ => {
                FakeVerifier
                    .verify(algorithm, key, message, signature)
                    .await
            }
        }
    }
}

struct Hosted {
    fault: Fault,
    secrets: FakeSecrets,
    clock: FakeClock,
    signing: Signing,
    nonces: AtomicU64,
}

fn hosted(fault: Fault) -> Hosted {
    let mut secrets = FakeSecrets::default();
    if fault != Fault::MissesTheSecret {
        secrets = secrets.with(CONFORMANCE_SECRET, CONFORMS);
    }
    if fault == Fault::HoldsAnUnsetSecret {
        secrets = secrets.with(UNSET, CONFORMS);
    }
    let now = if fault == Fault::IsBehind {
        WRITTEN - jiff::SignedDuration::from_secs(1)
    } else {
        WRITTEN
    };
    Hosted {
        fault,
        secrets,
        clock: FakeClock::at(now),
        signing: Signing(fault),
        nonces: AtomicU64::new(1),
    }
}

impl Host for Hosted {
    type Http = Unsent;
    type Secrets = FakeSecrets;
    type Clock = FakeClock;
    type Signer = Signing;
    type Verifier = Signing;
    type Sql = ScriptedSql;
    type Kv = FakeKv;

    fn connect(&self, base: Base<'_>, _: &Outbound) -> Result<Unsent, String> {
        if self.fault == Fault::ReachesNothing {
            return Err(format!("{base} is out of reach"));
        }
        Ok(Unsent)
    }

    fn var(&self, name: &str) -> Option<Cow<'_, str>> {
        match (name, self.fault) {
            (CONFORMANCE_VAR, fault) if fault != Fault::MissesTheVariable => {
                Some(Cow::Borrowed(CONFORMS))
            }
            (CONFORMANCE_EMPTY, Fault::ReadsAnEmptyVariable) => Some(Cow::Borrowed("")),
            (UNSET, Fault::ReadsAnUnsetVariable) => Some(Cow::Borrowed(CONFORMS)),
            _ => None,
        }
    }

    fn secrets(&self) -> &FakeSecrets {
        &self.secrets
    }

    fn clock(&self) -> &FakeClock {
        &self.clock
    }

    fn signer(&self) -> &Signing {
        &self.signing
    }

    fn verifier(&self) -> &Signing {
        &self.signing
    }

    fn sql(&self, _: SqlAt<'_>) -> impl Future<Output = Result<ScriptedSql, String>> {
        ready(Ok(ScriptedSql::default()))
    }

    fn kv(&self, _: KvAt<'_>) -> impl Future<Output = Result<FakeKv, String>> {
        ready(Ok(FakeKv::default()))
    }

    fn nonce(&self) -> String {
        match self.fault {
            Fault::GivesNoNonce => String::new(),
            Fault::RepeatsItsNonce => "1".to_owned(),
            _ => self.nonces.fetch_add(1, Ordering::Relaxed).to_string(),
        }
    }
}

fn run(fault: Fault) -> Result<(), Failure> {
    pollster::block_on(host_conformance(&hosted(fault)))
}

#[test]
fn a_host_keeping_every_promise_passes() {
    assert_eq!(run(Fault::Conforming), Ok(()));
}

#[test]
fn a_host_breaking_a_promise_is_refused() {
    let cases = [
        (
            Fault::MissesTheVariable,
            "a variable the platform sets was not read as set",
        ),
        (
            Fault::ReadsAnEmptyVariable,
            "a variable set empty was read as set",
        ),
        (
            Fault::ReadsAnUnsetVariable,
            "a variable the platform does not set was read",
        ),
        (
            Fault::MissesTheSecret,
            "a secret the platform holds was not read as held",
        ),
        (
            Fault::HoldsAnUnsetSecret,
            "a secret the platform does not hold was not refused as missing",
        ),
        (Fault::RepeatsItsNonce, "two nonces were alike"),
        (Fault::GivesNoNonce, "two nonces were alike"),
        (
            Fault::IsBehind,
            "the clock is behind the time the host suite was written",
        ),
        (
            Fault::RefusesToSign,
            "a signature the host made was not verified for its message alone",
        ),
        (
            Fault::VerifiesEverything,
            "a signature the host made was not verified for its message alone",
        ),
        (
            Fault::VerifiesNothing,
            "a signature the host made was not verified for its message alone",
        ),
        (Fault::ReachesNothing, "an https base could not be reached"),
    ];
    for (fault, failure) in cases {
        assert_eq!(run(fault), Err(Failure(failure.to_owned())), "{failure}");
    }
}

#[test]
fn a_host_holding_its_secret_at_another_value_is_refused() {
    let misnamed = Hosted {
        secrets: FakeSecrets::default().with(CONFORMANCE_SECRET, "other"),
        ..hosted(Fault::Conforming)
    };
    assert_eq!(
        pollster::block_on(host_conformance(&misnamed)),
        Err(Failure(
            "a secret the platform holds was not read as held".to_owned()
        ))
    );
}

#[test]
fn a_host_that_runs_no_model_refuses_every_binding() {
    let host = hosted(Fault::Conforming);
    for binding in [
        herald_ports::Binding::SpinLlm,
        herald_ports::Binding::WorkersAi("AI"),
    ] {
        assert_eq!(host.inference(binding).err(), Some(crate::unbound(binding)));
    }
    assert_eq!(
        crate::unbound(herald_ports::Binding::SpinLlm),
        "this host runs no model through Spin's llm interface; herald doctor names the hosts that do"
    );
    let made = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut bind = crate::counted::binding(&host, &made);
    assert_eq!(
        bind("ai", herald_ports::Binding::SpinLlm).err(),
        Some(format!(
            "the model ai is not run here: {}",
            crate::unbound(herald_ports::Binding::SpinLlm)
        ))
    );
}

#[test]
fn a_host_that_keeps_no_log_of_its_own_hands_herald_nothing_to_hear_scrub_or_warn_with() {
    let host = hosted(Fault::Conforming);
    assert!(host.heard().is_none());
    assert!(host.scrubber().is_none());
    assert!(host.missed().is_none());
}

#[test]
fn a_host_with_no_timer_of_its_own_pauses_nothing_and_waits_before_no_request() {
    let host = hosted(Fault::Conforming);
    assert!(host.pauser().is_none());
    assert!(host.timer().is_none());
}

#[test]
fn the_hosts_signer_seals_opens_and_draws_as_the_fake_does() {
    let signing = Signing(Fault::Conforming);
    let key = SharedKey::from_text(&Secret::named(CONFORMANCE_SECRET, CONFORMS)).unwrap();
    let sealing = Sealing::new("conformance", b"bound");
    let sealed = pollster::block_on(signing.seal(&key, sealing, MESSAGE)).unwrap();
    assert_eq!(
        sealed,
        pollster::block_on(FakeSigner.seal(&key, sealing, MESSAGE)).unwrap()
    );
    let opened = pollster::block_on(signing.open(&key, sealing, &sealed)).unwrap();
    assert_eq!(opened.expose(), MESSAGE);
    assert_eq!(signing.bytes(3).unwrap().len(), 3);
}
