//! How herald's own requests reach the services a config names, and the
//! bounds a request on others' behalf keeps (ADR-0007).

use jiff::SignedDuration;
use lunarlight_clock::Timeout;
use lunarlight_egress::{Outward, Policy, Proxy, Roots};
use lunarlight_pace::Retry;

/// How herald's own requests reach the services a config names. None of it
/// applies to the hosts herald reaches on others' behalf (ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outbound {
    /// How long a connection may take to open.
    pub connect: SignedDuration,
    /// How long a request may take, from sending it to the end of its
    /// answer.
    pub total: SignedDuration,
    /// The proxy herald's own requests go through.
    pub proxy: Proxy,
    /// The certificate authorities trusted beside the Mozilla roots, where
    /// the config names a file of them.
    pub roots: Option<Roots>,
    /// The most bytes of a response's body read.
    pub body: usize,
    /// How a request herald may repeat is sent again where it failed in a
    /// way that may pass (ADR-0125).
    pub retry: Retry,
}

impl Outbound {
    /// How long a connection may take to open where the config says
    /// nothing.
    pub const CONNECT: SignedDuration = SignedDuration::from_secs(10);
    /// How long a request may take where the config says nothing.
    pub const TOTAL: SignedDuration = SignedDuration::from_secs(30);
    /// The most bytes of a response's body read where the config says
    /// nothing: the npm registry's packument of a long-lived package is the
    /// largest answer herald asks for.
    pub const BODY: usize = 32 << 20;
    /// The most bytes of a response's body a config may let herald read:
    /// four times the default.
    pub const BODY_MOST: usize = Self::BODY * 4;
    /// How many more times a request is sent where the config says
    /// nothing.
    pub const RETRIES: u32 = 2;
    /// The most more times a config may send a request: four times the
    /// default.
    pub const RETRIES_MOST: u32 = Self::RETRIES * 4;
    /// The first wait before a request is sent again where the config says
    /// nothing.
    pub const RETRY_WAIT: SignedDuration = SignedDuration::from_secs(1);
    /// The longest first wait a config may set: four times the default.
    pub const RETRY_WAIT_MOST: SignedDuration = SignedDuration::from_secs(4);
    /// The longest `Retry-After` waited out where the config says nothing.
    pub const RETRY_AFTER: SignedDuration = SignedDuration::from_mins(1);
    /// The longest `Retry-After` a config may let herald wait out: four
    /// times the default.
    pub const RETRY_AFTER_MOST: SignedDuration = SignedDuration::from_mins(4);
    /// How a request is sent again where the config says nothing.
    pub const RETRY: Retry = Self::retry(Self::RETRIES, Self::RETRY_WAIT, Self::RETRY_AFTER);
    /// The settings where the config says nothing.
    pub const STANDARD: Self = Self {
        connect: Self::CONNECT,
        total: Self::TOTAL,
        proxy: Proxy::Environment,
        roots: None,
        body: Self::BODY,
        retry: Self::RETRY,
    };
    /// The most a connection to a host reached on others' behalf may take
    /// to open, whatever the config says (ADR-0007).
    pub const PUBLIC_CONNECT: SignedDuration = SignedDuration::from_secs(5);
    /// The most a request to a host reached on others' behalf may take,
    /// whatever the config says (ADR-0007).
    pub const PUBLIC_TOTAL: SignedDuration = SignedDuration::from_secs(10);

    /// How a request herald may repeat is sent again: `retries` more times
    /// after its first, where it failed in a way that may pass, a time-out
    /// included; first after `wait`, doubled before each time after and
    /// never longer than `after`; or after the wait its `Retry-After` asks
    /// for, where that is no longer than `after`. A rate limit that names
    /// only when it resets is not waited out (ADR-0125).
    #[must_use]
    pub const fn retry(retries: u32, wait: SignedDuration, after: SignedDuration) -> Retry {
        Retry {
            attempts: retries.saturating_add(1),
            wait: wait.unsigned_abs(),
            longest: after.unsigned_abs(),
            timed_out: true,
            reset: false,
        }
    }

    /// These settings, taking `total` from `HERALD_TIMEOUT_MS` where the
    /// host sets it to a whole number of milliseconds.
    #[must_use]
    pub fn timed(mut self, timeout_ms: Option<&str>) -> Self {
        if let Some(total) = timeout_ms
            .and_then(|millis| millis.parse::<u64>().ok())
            .filter(|millis| *millis > 0)
            .and_then(|millis| i64::try_from(millis).ok())
        {
            self.total = SignedDuration::from_millis(total);
        }
        self
    }

    /// The bounds of a request to a host reached on others' behalf: these
    /// settings', within ADR-0007's ceilings, through no proxy, trusting
    /// only the Mozilla roots, and sent once (ADR-0125).
    #[must_use]
    pub fn public(&self) -> Self {
        Self {
            connect: self.connect.min(Self::PUBLIC_CONNECT),
            total: self.total.min(Self::PUBLIC_TOTAL),
            proxy: Proxy::Direct,
            roots: None,
            body: self.body.min(Self::BODY),
            retry: Retry::NEVER,
        }
    }

    /// How long a request may take as a whole: [`total`](Self::total), or
    /// the standard egress wait where it is no time at all, which no config
    /// gives.
    #[must_use]
    pub fn lasting(&self) -> Timeout {
        timeout(self.total, Policy::STANDARD.longest_wait())
    }

    /// The egress policy these settings hold a request to: their bounds,
    /// proxy and roots, internal addresses allowed, as the bases a config
    /// names are its own to choose, and no redirect followed (ADR-0007). A
    /// request may go quiet for as long as it may take as a whole. A length
    /// of no time, which no config gives, is the standard one.
    #[must_use]
    pub fn policy(&self) -> Policy {
        let lasting = self.lasting();
        Policy {
            connect: timeout(self.connect, Policy::STANDARD.connect),
            idle: lasting,
            total: Some(lasting),
            body_most: self.body,
            proxy: self.proxy.clone(),
            roots: self.roots.clone(),
            ..Policy::STANDARD
        }
        .outward(Outward::InternalAllowed)
    }
}

/// `length` as a timeout, its sign dropped, or `otherwise` where it is no
/// time at all.
fn timeout(length: SignedDuration, otherwise: Timeout) -> Timeout {
    Timeout::new(length.unsigned_abs()).unwrap_or(otherwise)
}

impl Default for Outbound {
    fn default() -> Self {
        Self::STANDARD
    }
}

#[cfg(test)]
mod tests {
    use std::future::ready;
    use std::time::Duration;

    use lunarlight_egress::Egress;
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response};
    use lunarlight_secret::SecretText;

    use super::*;

    #[test]
    fn a_whole_number_of_milliseconds_takes_the_place_of_total() {
        let timed = Outbound::STANDARD.timed(Some("2500"));
        assert_eq!(timed.total, SignedDuration::from_millis(2500));
        assert_eq!(timed.connect, Outbound::CONNECT);
        for kept in [None, Some("0"), Some("-5"), Some("soon"), Some("1.5")] {
            assert_eq!(
                Outbound::STANDARD.timed(kept),
                Outbound::STANDARD,
                "{kept:?}"
            );
        }
    }

    #[test]
    fn a_request_on_others_behalf_keeps_the_ceilings_no_proxy_and_no_roots() {
        let generous = Outbound {
            connect: SignedDuration::from_secs(20),
            total: SignedDuration::from_mins(2),
            proxy: Proxy::At(SecretText::plain("https://proxy.example")),
            roots: Some(Roots {
                origin: "ca.pem".to_owned(),
                pem: String::new(),
            }),
            body: Outbound::BODY_MOST,
            retry: Outbound::RETRY,
        };
        assert_eq!(
            generous.public(),
            Outbound {
                connect: Outbound::PUBLIC_CONNECT,
                total: Outbound::PUBLIC_TOTAL,
                proxy: Proxy::Direct,
                roots: None,
                body: Outbound::BODY,
                retry: Retry::NEVER,
            }
        );
        let brisk = Outbound {
            connect: SignedDuration::from_secs(1),
            total: SignedDuration::from_secs(2),
            ..Outbound::STANDARD
        };
        assert_eq!(brisk.public().connect, SignedDuration::from_secs(1));
        let small = Outbound {
            body: 1024,
            ..Outbound::STANDARD
        };
        assert_eq!(small.public().body, 1024);
        assert_eq!(Outbound::BODY_MOST, 128 << 20);
        assert_eq!(brisk.public().total, SignedDuration::from_secs(2));
    }

    /// A server that answers every request it is sent.
    struct Answers;

    impl Http for Answers {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
            ready(Ok(Response::new(204, Headers::new(), Vec::new())))
        }
    }

    #[test]
    fn a_base_of_one_label_is_reached_as_a_container_s_name_is() {
        let asked = |outward| {
            let policy = Policy::STANDARD.outward(outward);
            let client = Egress::hosted(Answers, policy).unwrap();
            let url = SecretText::plain("https://db/api");
            pollster::block_on(client.send(Request::new(Method::Get, url)))
        };
        let configured = Outbound::STANDARD.policy().outward;
        assert_eq!(asked(configured).unwrap().status, 204);
        assert!(asked(Outward::NamesUnchecked).is_err());
    }

    #[test]
    fn a_policy_holds_requests_to_the_settings_and_lets_them_reach_their_own_bases() {
        let roots = Roots {
            origin: "ca.pem".to_owned(),
            pem: "-----BEGIN CERTIFICATE-----".to_owned(),
        };
        let configured = Outbound {
            connect: SignedDuration::from_secs(3),
            total: SignedDuration::from_secs(7),
            proxy: Proxy::At(SecretText::plain("https://proxy.example")),
            roots: Some(roots.clone()),
            body: 1024,
            retry: Outbound::RETRY,
        };
        assert_eq!(
            configured.policy(),
            Policy {
                connect: Timeout::seconds::<3>(),
                idle: Timeout::seconds::<7>(),
                total: Some(Timeout::seconds::<7>()),
                body_most: 1024,
                proxy: Proxy::At(SecretText::plain("https://proxy.example")),
                roots: Some(roots),
                outward: lunarlight_egress::Outward::InternalAllowed,
                ..Policy::STANDARD
            }
        );
        let timeless = Outbound {
            connect: SignedDuration::ZERO,
            total: SignedDuration::ZERO,
            ..Outbound::STANDARD
        };
        assert_eq!(timeless.policy().connect, Policy::STANDARD.connect);
        assert_eq!(timeless.policy().total, Policy::STANDARD.total);
        assert_eq!(timeless.policy().idle, Policy::STANDARD.idle);
        assert_eq!(
            Outbound {
                total: SignedDuration::from_secs(-4),
                ..Outbound::STANDARD
            }
            .policy()
            .total,
            Some(Timeout::seconds::<4>())
        );
    }

    #[test]
    fn a_request_is_sent_three_times_in_all_a_second_then_two_apart_and_a_time_out_again() {
        assert_eq!(
            Outbound::STANDARD.retry,
            Retry {
                attempts: 3,
                wait: Duration::from_secs(1),
                longest: Duration::from_mins(1),
                timed_out: true,
                reset: false,
            }
        );
        assert_eq!(Outbound::RETRIES_MOST, 8);
        assert_eq!(Outbound::RETRY_WAIT_MOST, SignedDuration::from_secs(4));
        assert_eq!(Outbound::RETRY_AFTER_MOST, SignedDuration::from_mins(4));
        let once = Outbound::retry(
            0,
            SignedDuration::from_secs(2),
            SignedDuration::from_mins(3),
        );
        assert_eq!(once.attempts, 1);
        assert_eq!(once.wait, Duration::from_secs(2));
        assert_eq!(once.longest, Duration::from_mins(3));
        let most = Outbound::retry(u32::MAX, Outbound::RETRY_WAIT, Outbound::RETRY_AFTER);
        assert_eq!(most.attempts, u32::MAX);
    }
}
