use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};

use herald_compose::{Answer, Composed, Host};
use herald_core::status;
use herald_flows::{Admission, Inbound, Round, Route, refusal};

use crate::engine::Engine;

/// What a request is answered where herald could not start for `why`.
pub(crate) fn unstarted(why: &str) -> Answer {
    refusal(
        status::SERVER_ERROR,
        format!("herald could not start: {why}"),
    )
    .into()
}

/// How a host composes herald.
pub trait Composing: Send + Sync + 'static {
    /// The host it is composed on.
    type Host: Host + 'static;

    /// herald composed.
    ///
    /// # Errors
    ///
    /// Why it cannot be.
    fn composed(
        &self,
    ) -> impl Future<Output = Result<Composed<'static, Self::Host>, String>> + Send;
}

/// herald composed by the first request that needs it, for a host that
/// builds its application per instance: a request that needs none is
/// answered before a store opens, and the one after a start that failed
/// tries again.
pub struct Lazily<C: Composing> {
    composing: C,
    kept: Mutex<Option<Arc<Composed<'static, C::Host>>>>,
}

impl<C: Composing> Lazily<C> {
    /// herald, not composed yet, as `composing` composes it.
    #[must_use]
    pub const fn new(composing: C) -> Self {
        Self {
            composing,
            kept: Mutex::new(None),
        }
    }

    /// herald, where a request composed it.
    #[must_use]
    pub fn composed(&self) -> Option<Arc<Composed<'static, C::Host>>> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// herald, composed now where no request composed it.
    async fn started(&self) -> Result<Arc<Composed<'static, C::Host>>, Box<Answer>> {
        if let Some(composed) = self.composed() {
            return Ok(composed);
        }
        let composed = self
            .composing
            .composed()
            .await
            .map_err(|why| Box::new(unstarted(&why)))?;
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(Arc::clone(kept.get_or_insert_with(|| Arc::new(composed))))
    }
}

impl<C: Composing> Engine for Lazily<C> {
    async fn answer(
        &self,
        by: (Route, &[&str]),
        inbound: &Inbound<'_>,
        admission: Admission,
    ) -> Answer {
        if let Some(reply) = by.0.fixed() {
            return herald_flows::Answered::from(reply).into();
        }
        match self.started().await {
            Ok(composed) => composed.answer(by, inbound, admission).await,
            Err(refused) => *refused,
        }
    }

    async fn round(&self, round: Round, authorization: Option<&str>) -> Answer {
        match self.started().await {
            Ok(composed) => composed.round(round, authorization).await,
            Err(refused) => *refused,
        }
    }
}

#[cfg(test)]
mod tests;
