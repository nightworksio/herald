# ADR-0148: Lunarlight verifies a webhook, and herald names its delivery by its endpoint

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to what herald is sent, and supersedes in part [ADR-0013](0013-a-webhook-delivery-is-admitted-once-released-when-it-fails-and-kept-for-a-week.md), decision 1; decision 4 superseded in part by [ADR-0151](0151-lunarlight-checks-an-activity-posted-to-an-inbox-and-herald-keeps-the-keys-it-was-checked-with.md)
**Date:** 2026-12-26

## Context

ADR-0007 verifies every inbound request before a parser reads it, and
ADR-0013 admits a delivery once, by a name its signature covers. herald
read each service's scheme in code of its own. `lunarlight_webhook` holds a
row for each of them and one verifier that reads the rows.

A GitHub or Forgejo webhook signs its body alone, so Lunarlight names one by
the SHA-256 of that body. Two hooks of one repository send the same body, so
that name alone would take the second for a replay of the first. The
signature in hex, which named it before, told two hooks apart only where
their secrets differ.

## Decision

1. **`lunarlight_webhook::verify` checks a webhook**, with its rows for
   GitHub, GitLab, Forgejo and Gitea, Discord, Slack and Matrix, held to
   `[server.inbound]`'s `replay_window` and `signatures`. ADR-0007's table,
   and the status each refusal is answered with, stay.
2. **A delivery is named by the endpoint it was posted to and by what its
   signature covers**: `sources.app:github:<SHA-256>`, or the id GitLab
   signs. One webhook posted to two endpoints is a delivery to each.
3. **`lunarlight_signature::cavage` signs a delivery to a follower's
   inbox**, byte for byte as herald signed it.
4. **An activity posted to an actor's inbox is read by herald's own code**,
   named by its signature in hex as before.

## Differences

Accepted by the owner (2026-12-26):

- A webhook admitted under its earlier name and sent again is admitted once
  more, until `keep_deliveries` has passed; the ledger skips what it would
  announce (ADR-0005).
- A header a scheme signs with that is sent twice refuses the request,
  where herald read the first.
- A signed time outside the window is named once the signature holds. A
  request whose signature does not hold is refused as forged, and counted
  so.
- A `webhook-id` that is empty or holds a full stop is refused, as its
  signature then covers more than one reading of it.
- A `v1,` entry that is not base64 is passed over, where it refused the
  request.
- A GitLab signing token written without `whsec_` is taken.
- A request not in its form is refused in Lunarlight's words ("the delivery
  carries no x-slack-signature").
- An actor whose key id holds any character outside printable ASCII is
  refused, as one holding a quote was.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **Lunarlight's name alone** | Two hooks with one body are one name, so a source would miss what the other was sent. |
| **The signature in hex, as before** | Two hooks that share a secret and a body are one name, and a sender rotating its key signs one delivery twice. |

## Consequences

- herald's core reads the claim of an ActivityPub activity alone.
- A service herald adds is a row of Lunarlight's, or a `Scheme` made for it.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): what is verified, and how
- [ADR-0013](0013-a-webhook-delivery-is-admitted-once-released-when-it-fails-and-kept-for-a-week.md): the admission this names a delivery for
