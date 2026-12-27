# ADR-0138: herald may depend on crates under the Hippocratic License 3.0

**Status:** Superseded by [ADR-0152](0152-herald-links-crates-under-permissive-licences-alone.md); extended [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md) decision 6; decision 2, for Lunarlight's crates, amended in place on 2026-12-10 by [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md)
**Date:** 2026-12-07

## Context

`cargo-deny` checks every dependency's licence against `deny.toml`'s allow
list ([ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md)
decision 6), which holds permissive licences alone. The maintainer's
Lunarlight workspace keeps Rust crates lifted largely from herald, under the
Hippocratic License 3.0. That licence has no SPDX identifier: SPDX lists
`Hippocratic-2.1` alone. Lunarlight's crates name it
`license = "LicenseRef-Hippocratic-3.0"`, inherited from its workspace
(ADR-0143).

Measured with `cargo-deny` 0.20.2, against herald's `[licenses]` table:

- A crate naming that file is `unlicensed`: the text scores 0.23 against
  the 0.9 confidence threshold, and the check fails.
- A crate whose manifest says `license = "LicenseRef-Hippocratic-3.0"` is
  `rejected` until the allow list names `LicenseRef-Hippocratic-3.0`, and
  passes once it does.
- A `[[licenses.clarify]]` entry giving the file `../../LICENSE.md`, the path
  `cargo metadata` reports for a workspace's inherited licence file, and the
  text's hash `0x8af673cf` makes the file crate pass, as a path dependency and
  as a git one. The same entry with another hash, or with the path
  `LICENSE.md`, leaves it `unlicensed`.
- A clarify entry for a crate herald does not link draws no warning.

## Decision

1. **The allow list names `LicenseRef-Hippocratic-3.0`.** A crate under the
   Hippocratic License 3.0 is accepted as one under MIT is. No other
   Hippocratic identifier is allowed: `Hippocratic-2.1` stays refused.
2. **A crate naming the licence by file is clarified in the change that
   adds it.** That change adds one `[[licenses.clarify]]` entry per crate,
   with `expression = "LicenseRef-Hippocratic-3.0"` and the licence file's
   path and hash, beside its dependency. A Lunarlight crate names the
   identifier and needs no entry.
3. **herald's own licence stays MIT OR Apache-2.0.** The README's Licence
   section names each Hippocratic crate a shipped build links.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **A licence exception per crate** | `cargo-deny` reads no expression from a file it scores at 0.23, so a clarify entry is needed in any case; an exception beside it would list the same crates again for a licence accepted as such. |
| **Clarify every Lunarlight crate ahead of its use** | An entry for a crate herald does not link raises no warning, so the list would drift from Lunarlight's crates unnoticed. |
| **`[licenses.private] ignore = true`, as Lunarlight's own `deny.toml` sets** | It skips the licence of every dependency marked `publish = false`, a git dependency's included, whatever its licence. |

## Consequences

- A Lunarlight crate, whose manifest names
  `license = "LicenseRef-Hippocratic-3.0"`, needs no clarify entry.
- A shipped build linking a Hippocratic crate holds code under that licence,
  whose conduct standards bind its licensees, beside code under herald's own
  MIT OR Apache-2.0.
- A clarify entry's hash holds the licence text fixed: a changed licence
  file fails `cargo deny` until the entry carries the new hash.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): the supply chain is pinned, audited and signed
- [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md): herald takes Lunarlight components behind its own APIs
