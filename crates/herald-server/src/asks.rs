//! What herald's application asks of the one task its host works on: each
//! request answered and each round run there, beside the host's other work
//! (ADR-0014), through a herald the host composed of what it borrows.

use std::net::IpAddr;

use herald_app::Engine;
use herald_compose::Answer;
use herald_core::status;
use herald_flows::{Admission, Inbound, Round, Route, refusal};
use tokio::sync::{mpsc, oneshot};

/// A request whose route herald's application found.
pub struct Asked {
    route: Route,
    named: Vec<String>,
    method: String,
    path: String,
    query: Option<String>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    peer: Option<IpAddr>,
    /// Whether its delivery is let through once, or again.
    pub admission: Admission,
}

impl Asked {
    fn of((route, named): (Route, &[&str]), inbound: &Inbound<'_>, admission: Admission) -> Self {
        Self {
            route,
            named: named.iter().map(|&name| name.to_owned()).collect(),
            method: inbound.method.to_owned(),
            path: inbound.path.to_owned(),
            query: inbound.query.map(ToOwned::to_owned),
            headers: inbound
                .headers
                .iter()
                .map(|&(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            body: inbound.body.to_vec(),
            peer: inbound.peer,
            admission,
        }
    }

    /// What `answered` gives the request, and the route it came by.
    pub async fn through<T>(
        &self,
        answered: impl AsyncFnOnce((Route, &[&str]), &Inbound<'_>) -> T,
    ) -> T {
        let named: Vec<&str> = self.named.iter().map(String::as_str).collect();
        let headers: Vec<(&str, &str)> = self
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let inbound = Inbound {
            method: &self.method,
            path: &self.path,
            query: self.query.as_deref(),
            headers: &headers,
            body: &self.body,
            peer: self.peer,
        };
        answered((self.route, &named), &inbound).await
    }
}

/// What herald's application asks for.
pub enum Work {
    /// A request, answered.
    Request(Box<Asked>),
    /// A round, asked for with the `Authorization` the request carried.
    Round(Round, Option<String>),
}

/// One thing herald's application asks for, and where its answer goes.
pub struct Ask {
    /// What it asks for.
    pub work: Work,
    /// Where the answer goes.
    pub answer: oneshot::Sender<Answer>,
}

/// Where herald's application asks its host's task.
pub struct Asks(mpsc::UnboundedSender<Ask>);

impl Asks {
    /// Where to ask, and what the host's task takes each thing asked from.
    #[must_use]
    pub fn new() -> (Self, mpsc::UnboundedReceiver<Ask>) {
        let (asks, asked) = mpsc::unbounded_channel();
        (Self(asks), asked)
    }

    /// What the host's task answers `work`: a refusal where it stopped.
    async fn ask(&self, work: Work) -> Answer {
        let (answer, answered) = oneshot::channel();
        drop(self.0.send(Ask { work, answer }));
        answered.await.unwrap_or_else(|_| {
            refusal(status::UNAVAILABLE, "the host stopped before it answered").into()
        })
    }
}

/// What `work` comes to sent to `answer`, or `work` dropped once nothing
/// waits for it: a connection past `[server] held` ends what it asked for.
pub(crate) async fn awaited<T>(mut answer: oneshot::Sender<T>, work: impl Future<Output = T>) {
    let done = tokio::select! {
        () = answer.closed() => return,
        done = work => done,
    };
    drop(answer.send(done));
}

impl Engine for Asks {
    async fn answer(
        &self,
        by: (Route, &[&str]),
        inbound: &Inbound<'_>,
        admission: Admission,
    ) -> Answer {
        let asked = Asked::of(by, inbound, admission);
        self.ask(Work::Request(Box::new(asked))).await
    }

    async fn round(&self, round: Round, authorization: Option<&str>) -> Answer {
        let authorization = authorization.map(ToOwned::to_owned);
        self.ask(Work::Round(round, authorization)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn work_nothing_waits_for_is_dropped_and_any_other_is_answered() {
        let (answer, answered) = oneshot::channel();
        awaited(answer, async { 7 }).await;
        assert_eq!(answered.await, Ok(7));
        let (answer, answered) = oneshot::channel::<()>();
        drop(answered);
        awaited(answer, std::future::pending()).await;
    }

    #[tokio::test]
    async fn a_host_that_stopped_refuses_what_it_is_asked() {
        let (asks, asked) = Asks::new();
        drop(asked);
        let answer = asks.round(Round::Poll, None).await;
        assert_eq!(answer.reply.status, 503);
        assert_eq!(
            answer.refused.as_deref(),
            Some("the host stopped before it answered")
        );
    }
}
