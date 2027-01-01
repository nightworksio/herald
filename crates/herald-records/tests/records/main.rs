//! Each record store over its backend, through the conformance suite every store passes.

#[cfg(test)]
mod branch;
#[cfg(test)]
#[path = "../forge/mod.rs"]
mod forge;
#[cfg(test)]
mod kept;
#[cfg(test)]
mod kv;
#[cfg(test)]
mod memory;
#[cfg(test)]
mod named;
#[cfg(test)]
mod rewritten;
#[cfg(test)]
mod sql;
