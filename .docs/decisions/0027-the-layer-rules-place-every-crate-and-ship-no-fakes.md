# ADR-0027: The layer rules place every crate, know every runtime, and ship no fakes

**Status:** Accepted; the kit `herald-peers` added by [ADR-0043](0043-instances-sign-with-ed25519-prove-their-objects-and-publish-a-key-set.md); decision 1's `yaml-rust2` amended in place on 2026-12-06 and its Lunarlight crates on 2026-12-10, and decision 6's bridges layer added on 2026-12-11, by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md); decision 6 superseded by [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) on 2026-12-15
**Date:** 2026-11-14

## Context

ADR-0001 orders the workspace in layers, and `herald-arch` holds that
order. Its kits row names `herald-sql`, a crate that no longer exists: the
SQL the SQL stores run is `herald-records`' own. The kits layer now also
holds the kinds' registry, the keys' encodings and AWS signing. The rules
allowed `ring` in the kits, though no kit names it and the runtime rule
refuses what it reaches. They also knew only some of the runtime and I/O
crates. A crate could name `herald-testing` as a normal dependency, since
the testing layer comes before every crate that would ship it. And the bans
on ambient I/O, together with the lints, left gaps: part of the filesystem
and the environment, ending the process, resolving names, reading elapsed
time, and printing.

## Decision

1. **The kits are `herald-aws`, `herald-keys`, `herald-kinds`,
   `herald-peers`, `herald-records` and `herald-wire`**, and they may name
   `base64`, `hmac`, `jiff`, `serde`, `serde_json`, `sha2` and `yaml-rust2`
   from outside the workspace, and the Lunarlight crates `lunarlight-aws`,
   `lunarlight-crypto`, `lunarlight-http`, `lunarlight-oauth` and
   `lunarlight-secret` (ADR-0143): `herald-aws` signs with them,
   `herald-keys` reads keys with them, and `herald-oauth` takes its
   vendors' addresses from them. `yaml-rust2` is the parser under the bounded YAML document
   `herald-wire` reads, which the importer and a forge source's read of a
   repository's workflows share.
2. **Every workspace crate has a place.** The placement test lists each one,
   and a crate no layer claims is a violation.
3. **No crate ships the fakes.** Naming `herald-testing` as a normal
   dependency is a violation unless the dependency is optional, turned on by
   a feature such as `conformance`.
4. **Before the I/O layers, no crate reaches a runtime, a network client, a
   database client, a platform binding or a source of randomness.** The list
   covers every such crate the workspace resolves, `ring` among them.
5. **Before the I/O layers, clippy bans every ambient read or write of the
   filesystem and the environment, ending the process, resolving names and
   reading elapsed time.** `dbg!` is denied everywhere. Printing to
   standard output or standard error is denied everywhere except where an
   I/O layer's log or a schema tool says it expects it.
6. **The bridges layer comes between the testing layer and the kits, and
   holds `herald-lunarlight` alone**, which converts herald's ports and
   values to Lunarlight's and back (ADR-0143). It may name `jiff` and the
   Lunarlight crates `lunarlight-clock`, `lunarlight-crypto`,
   `lunarlight-http`, `lunarlight-secret` and `lunarlight-store` from
   outside the workspace. A kit, a source, a destination, a store and the
   composition name it, since a kit names no other kit; the ports and the
   testing layer come before it.

## Consequences

**A new crate must be placed before it builds**, and a new runtime crate
that a core crate reaches is caught by the rule that names it.

**A conformance build still carries the suites**, behind its feature.

## Related

- [ADR-0001](0001-a-sans-io-core-behind-ports.md): the layers and their rules, its kits row superseded here
- [ADR-0008](0008-every-line-is-covered-and-no-mutant-survives.md): the gates `herald-arch` runs among
- [ADR-0017](0017-herald-runs-wherever-code-runs-from-one-native-binary-and-one-wasm-module.md): the composition layer and the drivers it added
