# ADR-0147: herald's chat destinations post through Lunarlight's chat and one kit

**Status:** Accepted; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to the chat destinations
**Date:** 2026-12-21

## Context

ADR-0146 keeps herald's product logic and takes everything else from
Lunarlight. `lunarlight_chat` cuts a post into the messages a chat takes,
measures each as it is sent, writes its request and reads the answer.
herald's chat destinations each did that in code of their own.

A destination of herald's keeps what is herald's: how much of a post one
message holds, the markup and the config's symbols, who is mentioned and as
what, the buttons that act, and what the ledger records.

## Decision

1. **One kit.** `herald-chat`, a kit in the layer rules (ADR-0027), turns an
   announcement into Lunarlight's `Post`, holds the cut to herald's profile
   and limits, and reads an answer into what the ledger records. A chat
   destination adds what its vendor alone has.
2. **herald's limits stay.** A text is cut leniently at the lengths herald's
   profile gives, so a post is cut where herald cut it, and is never refused
   for its length or for Markdown that cannot be read.
3. **A route's steps are planned from the destination's own cut**
   (`Reach::parts`). An edit under way takes, beside the steps it recorded,
   each part they did not plan (`herald_core::resumed`), so no part of a
   post in flight is lost.
4. **A post is cut once.** Lunarlight writes each message from the whole
   cut, so a destination remembers the last post it cut (`Cuts`), and every
   step of a post shares it.
5. **An upgrade edits no post.** A revision's digest is of herald's own
   parts, as before, so a post already made reads as unchanged.

## Differences

### Microsoft Teams

| What | Before | Now |
| --- | --- | --- |
| JSON members of a card; a preview's headers | sorted; `User-Agent` before `Content-Type` | Lunarlight's order |
| a part whose card passes 28 KB (80 KB for the bot) | refused | cut into more messages |
| a title and links that alone pass it | refused, naming both sizes | refused: "Microsoft Teams: a piece of the post that is never cut is longer than a message may be" |
| a link longer than 512 characters, or past 25 buttons | a button | shown under the text as a link |
| a button's URL holding a character no URL holds | written as given | percent-encoded |
| a `*`, `~`, `` ` ``, `[` or `]` in the text of a link shown under the post | as written | escaped, so it shows as it is |
| a scheme written `HTTPS:` in a post's link | written as given | lower case |
| a post with a blank title | a blank title | the project's name |
| a `[people]` name longer than 64 characters | mentioned by it | mentioned by the label and a number |
| a deletion answered 404 or 410 | refused | done, as on herald's other destinations |
| a `conversation` of more than 255 bytes, or holding a space or a character outside ASCII | sent | refused |
| `threads = true` where `conversation` is itself a thread (`;messageid=`) | parts posted to `replyChains` under it | parts posted in that thread |
| an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
| what Teams says of a refusal | as sent | with credentials withheld |
| a `symbols` entry that is a letter, a digit or ASCII punctuation other than `-`, `*`, `+` or `_`, such as `done = "x"` | written | refused at load, naming a symbol to give |

### Open for the owner

1. **Every difference above.** None is yet accepted.

## Alternatives

- **Pass the cut through every flow.** `Reach::send` would take the cut
  beside the announcement. Every destination would carry a type four of
  them use, and a cut is a function of the post alone, so remembering the
  last one gives the same answer with no caller changed.
- **Cut a post anew for each message.** The text of a long post is
  measured many times in one cut, and a post of `n` messages would be cut
  `n + 2` times, on hosts that bound a request's CPU time.
- **One mapping in each destination.** Four copies of how an answer
  becomes a wait or a refusal would drift apart.

## Consequences

- A chat herald does not reach yet needs its vendor's options, its
  mentions and its profile; the cut, the requests and the answers are
  written already.
- What Lunarlight does not do stays in herald until it does: a Teams card
  that only mentions members, a preview that names a webhook's secret in
  place of its URL, and a cut made before a bot has its token.
