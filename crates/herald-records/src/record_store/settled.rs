//! A write or a removal that met an unreachable store, settled by reading
//! the record back, so one that landed is never made twice (ADR-0125).

use herald_ports::StoreError;

use super::RecordStore;
use crate::records::{RecordBackend, Wrote};

impl<R: RecordBackend> RecordStore<R> {
    /// `bytes` written at `path` in place of what `replacing` names; where
    /// the write met an unreachable store, the record read back, and the
    /// write taken as done where it holds `bytes`, sent again where it holds
    /// what it held, and lost to another write otherwise, so a write that
    /// landed is never made twice (ADR-0125). A write sent again that is
    /// refused as lost fails as the write before it did, as what refused it
    /// may be that write's own unfinished part.
    pub(super) async fn settled_write(
        &self,
        path: &str,
        bytes: &[u8],
        replacing: Option<&str>,
    ) -> Result<Wrote, StoreError> {
        let mut tries = self.attempts.get();
        let mut before = None;
        loop {
            let failed = match (self.records.write(path, bytes, replacing).await, before) {
                (Err(failed @ StoreError::Unavailable { .. }), _) if tries > 1 => failed,
                (Ok(Wrote::Conflict), Some(failed)) => return Err(failed),
                (wrote, _) => return wrote,
            };
            before = Some(failed.clone());
            tries -= 1;
            match self.records.read(path).await.map_err(|_| failed)? {
                Some(held) if held.bytes == bytes => return Ok(Wrote::Written),
                Some(held) if Some(held.token.as_str()) == replacing => {}
                None if replacing.is_none() => {}
                _ => return Ok(Wrote::Conflict),
            }
        }
    }

    /// The record at `path` removed where it is still the one `replacing`
    /// names; where the removal met an unreachable store, the record read
    /// back, and the removal taken as done where it is gone, sent again
    /// where it is unchanged, and lost to another write otherwise
    /// (ADR-0125). A removal sent again that is refused as lost fails as the
    /// removal before it did.
    pub(super) async fn settled_removal(
        &self,
        path: &str,
        replacing: &str,
    ) -> Result<Wrote, StoreError> {
        let mut tries = self.attempts.get();
        let mut before = None;
        loop {
            let failed = match (self.records.remove(path, replacing).await, before) {
                (Err(failed @ StoreError::Unavailable { .. }), _) if tries > 1 => failed,
                (Ok(Wrote::Conflict), Some(failed)) => return Err(failed),
                (removed, _) => return removed,
            };
            before = Some(failed.clone());
            tries -= 1;
            match self.records.read(path).await.map_err(|_| failed)? {
                None => return Ok(Wrote::Written),
                Some(held) if held.token == replacing => {}
                Some(_) => return Ok(Wrote::Conflict),
            }
        }
    }
}

#[cfg(test)]
mod tests;
