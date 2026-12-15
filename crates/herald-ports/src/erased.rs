use std::future::Future;
use std::pin::Pin;

use herald_core::{Entry, Key, Marker};

use crate::markers::{MarkedThread, Markers, MarkersError};

/// A future boxed, as a trait object's methods return one.
pub type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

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
}
