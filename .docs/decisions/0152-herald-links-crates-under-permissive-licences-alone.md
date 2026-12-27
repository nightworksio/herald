# ADR-0152: herald links crates under permissive licences alone

**Status:** Accepted; supersedes [ADR-0138](0138-herald-may-depend-on-crates-under-the-hippocratic-license-3-0.md)
**Date:** 2026-12-27

## Context

ADR-0138 let `deny.toml` allow the Hippocratic License 3.0, as Lunarlight's
crates were under it. Every package of Lunarlight at `9ddc24706` is under
`MIT OR Apache-2.0`, as herald is, and no other crate herald links names
the Hippocratic licence.

## Decision

1. **`deny.toml`'s allow list holds permissive licences alone**, and names no
   licence by a `LicenseRef-`.
2. **The README's Licence section names Lunarlight, and no longer each of its
   crates.** herald's own licence stays MIT OR Apache-2.0.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Leave the entry in the list** | A crate under that licence would pass the check unread, where its conduct standards bind whoever ships herald. |

## Consequences

- A crate under the Hippocratic licence fails `cargo deny`.
- A build of herald holds no code whose licence asks more than notice.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): the supply chain is pinned, audited and signed
- [ADR-0143](0143-herald-takes-lunarlight-components-behind-its-own-apis.md): herald takes Lunarlight components
