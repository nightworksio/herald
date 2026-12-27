# ADR-0151: Lunarlight checks an activity posted to an inbox, and herald keeps the keys it was checked with

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to the ActivityPub inbox, and supersedes in part [ADR-0148](0148-lunarlight-verifies-a-webhook-and-herald-names-its-delivery-by-its-endpoint.md), decision 4
**Date:** 2026-12-27

## Context

ADR-0007 takes an activity as its sender's only where the key of the actor
it names signed it, and ADR-0148 left that check in herald's own code.
`lunarlight_activitypub::Inbox` makes the same check in the same two steps:
what can be seen of the delivery first, with no fetch, and the key's
signature and the activity's actor after it. `Owned::kept` takes a key
herald holds from an earlier delivery.

## Decision

1. **`lunarlight_activitypub::Inbox` checks an activity**, for the host the
   config names, held to `[server.inbound]`'s `replay_window` and `covered`.
2. **herald keeps the keys.** It reads a key's document through its client
   that reaches only public addresses, no further than `document`, keeps the
   key with its owner, and reads the document again once the refresh passes,
   or where an activity does not hold under a kept key read longer ago than
   its reread. A kept key that no longer reads as one is read again.
3. **A document that names no `@context` is read as Activity Streams**, as
   Activity Streams 2.0 asks of one served as `application/activity+json`,
   and a media type with a parameter RFC 9110 does not write is read past it.
4. **An activity is read as far as its body**, which the server has already
   bounded; `document` bounds only what herald fetches.
5. **A follower's inboxes are read by `lunarlight_activitypub::Actor`.**
6. **A delivery is named by what its signature covers**, as
   `lunarlight_activitypub::Verified::name` digests it: its
   target, its host, its date and its body's digest. Whoever sees an ECDSA
   signature can write a second one that holds over the same bytes, so a
   signature's own bytes would let one delivery through twice; and no
   signature covers the key's id, so the id is no part of the name either.

## Differences

Accepted by the owner (2026-12-27).

Taken where herald refused it:

- An Ed25519 key, and an ECDSA key on P-256 or P-384, beside an RSA one; and
  an RSA key published as a PEM `RSA PUBLIC KEY`.
- A body covered by `Content-Digest`, or by a SHA-512 `Digest`.
- A signature that covers its own `(created)` or `(expires)`, and
  parameters written without quotes.
- A key at a URL of its own that answers a stub of its actor, where the
  actor's own document lists the key.
- An activity whose `id` is `null`, as one with none.
- A follower's shared inbox named by `sharedInbox` outside `endpoints`.

Refused where herald took it:

- A document or an activity in which an object has a key twice, that nests
  deeper than 32, or that names a `@context` without Activity Streams.
- An activity with no `type`, which herald took and then ignored.
- An actor's document with a member that is read, such as `outbox` or
  `name`, of another type than Activity Streams gives it.
- A delivery with two `Signature` headers, or one over 8192 bytes. A header
  a signature covers that is sent twice is read as both values.
- A delivery of which any digest names another body, not only the first
  SHA-256.
- A signature past its own `expires`, or made ahead of now past the window.
- A key's id whose host is no host name, such as one holding `_`.

Said otherwise:

- A delivery let through before the update and sent again within the replay
  window after it is let through once more. A follow taken twice is kept
  once.
- A refusal is in Lunarlight's words ("the delivery was signed for another
  host"). It names no longer the URL of a key that is no HTTPS id.
- An activity that is no JSON object, or names no actor, is refused as that,
  where it was refused as naming another actor.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **herald's own check, as before** | Two readers of one signature format are two places for a mistake that lets a forged activity through. |
| **A document must name its `@context`** | Activity Streams 2.0 has a reader assume it, and herald took such documents before. |

## Consequences

- herald's core holds no reader of a signature.
- The keys a store keeps read as they were written, and are kept in the same
  form.

## Related

- [ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md): what is verified, and what a hostile key costs
- [ADR-0148](0148-lunarlight-verifies-a-webhook-and-herald-names-its-delivery-by-its-endpoint.md): the webhooks, checked the same way
