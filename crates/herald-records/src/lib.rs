//! herald's `Store` kept one record per path (ADR-0001, ADR-0005), over any
//! backend that replaces a record only as it was read.
//!
//! A backend implements [`RecordBackend`]: it reads a record's bytes with
//! the token a write must name to replace them, lists a directory, and
//! writes or removes a record only where it still holds what that token
//! names. [`RecordStore`] is the `Store` over it: the paths each kind of
//! record is kept at, the version kept beside each record, and the
//! compare-and-set built on the backend's. A name too long for a store's key
//! is its digest there, and a record an earlier herald kept under the name
//! itself is found all the same (ADR-0159). [`SqlRecords`] is the backend over
//! the `Sql` port, which the SQL stores share, and [`KvRecords`] the one over
//! the `Kv` port, which the key-value stores share. [`BranchRecords`] is the
//! one over a [`Branch`] of a repository, which the stores on GitHub, GitLab
//! and Forgejo share (ADR-0156). [`RecordStore`] is also a `Keyring`, and [`MemoryKeyring`] keeps keys in memory alone. [`Served`]
//! answers a store endpoint from the database a herald server keeps, and
//! [`Behind`] is that database reached from elsewhere (ADR-0119).

mod behind;
mod branch;
mod catalog;
mod keyring;
mod kv;
mod memory;
mod paths;
mod place;
mod record_store;
mod records;
mod seal;
mod sql;

pub use behind::{Behind, STORE, Served, Unserved};
pub use branch::{Branch, BranchRecords, BranchStore};
pub use catalog::{Fields, RECORDS, Record};
pub use keyring::MemoryKeyring;
pub use kv::{KvRecords, KvStore};
pub use memory::Memory;
pub use record_store::{RecordStore, switched};
pub use records::{Blob, RecordBackend, Wrote};
pub use seal::Seal;
pub use sql::{LAYOUT, SqlRecords, SqlStore};
