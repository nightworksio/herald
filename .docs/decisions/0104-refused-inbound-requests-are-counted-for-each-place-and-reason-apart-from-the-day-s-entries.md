# ADR-0104: Refused inbound requests are counted for each place and reason, apart from the day's entries

**Status:** Accepted
**Date:** 2026-11-29

## Context

[ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)
decision 1 makes a refused inbound request (an unverified signature, a
replay) an entry of the day's activity record, and decision 3 bounds the
entries at `activity.most` a day. A refused request is refused before
herald knows who sent it, so anyone who reaches a source's or a GitHub
App's webhook, an app, a destination's interactions or herald's inbox can
send them. As entries, each would force one store write and take one of
the day's `most` places, so a flood of them would push the day's events
and presses out of the record.

## Decision

1. **A refused request is counted, never an entry.** The day's record
   holds, apart from its entries, a `refused` list of one count for each
   place and reason: `to`, the config's name for where the request was
   sent (every refusal is reached only after that name is found in the
   config), `why` (`unverified` or `replay`), `count` and `last`, the time
   of the last counted. A refused request takes no entry's place, and
   nothing it carried is kept: no body, header, token or address.
2. **A place's and reason's count is written at most once a period.** A
   run counts the requests it refuses in memory and writes those of one
   place and reason when one is refused and none of them were written in
   the last `[store] activity.refusals_every`; those refused in between
   are written with the next one refused after that. The period is "1m"
   where absent and from "1m" to "1h": no shorter, so no setting lets a
   flood write a place's and reason's count more than once a minute; no
   longer, so a run that ends holding counts, which leaves them
   unwritten, loses at most an hour of them.
3. **`herald status` reads the counts** after the entries, one line for
   each place and reason summed over the days its window reaches, and
   under `refused` in its JSON; `--route` and `--source` leave them out,
   and as they name no repository none is withheld.
4. **This supersedes** ADR-0099 decision 1 in part: refused inbound
   requests are counted here, not kept as entries.

## Alternatives

| Option | Why not |
|--------|---------|
| **Each refused request an entry** | An outsider forces one store write a request and fills the day's `most`, pushing its real entries out. |
| **A count written for each refused request** | An outsider still forces one store write a request. |
| **Refused requests as entries under a daily cap of their own** | An outsider still forces one store write a request until the cap is reached, and then hides every later refusal of the day. |
| **A period shorter than a minute** | Each place and reason a flood reaches would write the store more often than the one-minute bound this record holds to. |

## Consequences

- A flood of refused requests writes the store at most once a period,
  and so at most once a minute, for each place and reason it reaches.
- Up to a period's counts of one place and reason are lost when the
  process ends.

## Related

- [ADR-0013](0013-a-webhook-delivery-is-admitted-once-released-when-it-fails-and-kept-for-a-week.md): admitted deliveries
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the activity record; decision 1 superseded in part
