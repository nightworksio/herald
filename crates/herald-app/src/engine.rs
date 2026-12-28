use std::future::Future;

use herald_compose::{Answer, Composed, Host};
use herald_flows::{Admission, Inbound, Round, Route};

/// What answers a request once herald's application found its route.
pub trait Engine: Send + Sync + 'static {
    /// The answer to `inbound`, which came by the route `by` names, its
    /// path naming what `by` holds beside it, its delivery admitted as
    /// `admission` says.
    fn answer(
        &self,
        by: (Route, &[&str]),
        inbound: &Inbound<'_>,
        admission: Admission,
    ) -> impl Future<Output = Answer> + Send;

    /// What comes of `round`, asked for with the header `authorization`.
    fn round(
        &self,
        round: Round,
        authorization: Option<&str>,
    ) -> impl Future<Output = Answer> + Send;
}

impl<H: Host + 'static> Engine for Composed<'static, H> {
    fn answer(
        &self,
        by: (Route, &[&str]),
        inbound: &Inbound<'_>,
        admission: Admission,
    ) -> impl Future<Output = Answer> + Send {
        Composed::answer(self, by, inbound, admission)
    }

    fn round(
        &self,
        round: Round,
        authorization: Option<&str>,
    ) -> impl Future<Output = Answer> + Send {
        Composed::round(self, round, authorization)
    }
}
