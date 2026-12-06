# ADR-0137: A part fits where the message its destination writes of it is within the destination's bound

**Status:** Accepted; extends [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md) decision 1 and [ADR-0094](0094-an-email-destination-writes-one-mime-message-and-sends-it-by-smtp-or-a-provider-s-api.md)
**Date:** 2026-12-06

## Context

The core cuts an announcement's body into parts that each fit the
destination's `Profile` limits, counted in characters or bytes of the text
([ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md)
decision 1). An email destination's bound is on the whole message it
writes: its header, its plain text and its HTML, each body in
quoted-printable
([ADR-0094](0094-an-email-destination-writes-one-mime-message-and-sends-it-by-smtp-or-a-provider-s-api.md)).
No count of the text says how long that message is, so the email profile
bounded each part's text at a twelfth of `max_bytes`, the most its message
could grow to.

Measured with `v0.1.0` and Resend's dry run, about 4.6 KB of release notes
went out as 20 messages with `max_bytes = 8000`, each request about 843
bytes, and as one message only from `max_bytes = 130000`.

## Decision

1. **A destination may say whether a part fits.** The core hands each
   candidate part to a test the caller gives: the part's text, whether it is
   the first part, the announcement's title, its marks and the link it
   leads to. The core cuts as it did, at a block where it can, then at a
   line, a word and a grapheme, keeping each part the test holds for.
2. **By default, the profile's limits test it.** A destination that gives no
   test of its own is measured as before: the part's text, as its profile
   counts length, within `text` for the first part and `followup` for each
   later one.
3. **An email destination writes the message.** Its test writes the message
   each of the step's mailings sends, header and both bodies, and holds
   where every one is within `max_bytes`. A later part is written with the
   longest id a later part can have, so the part fits whichever it becomes.
   The largest part that fits is sent whole; one more character does not
   fit. The profile's own limits bound a part's text by `max_bytes`.
4. **Preview cuts as a run does.** Preview reaches each route's destination
   with placeholder secrets, as its wire view does, and cuts with the
   destination's test, falling back to the profile's limits where the
   destination cannot be reached.

## Consequences

- An announcement goes out in as few messages as `max_bytes` holds.
- A part is written several times while it is cut: once for each length
  tried, each time for every mailing of a step.
- Every destination other than email keeps its limits as they were.

## Alternatives considered

- **A tighter bound from the text itself.** Counting ASCII as one byte and
  the HTML as measured comes closer than a twelfth, but is still a guess at
  what the encoder writes, and wrong for text beyond ASCII.
- **A larger default `max_bytes`.** Typical notes would fit one message,
  and a route that sets a small bound would still send ten times the
  messages its bound holds.
