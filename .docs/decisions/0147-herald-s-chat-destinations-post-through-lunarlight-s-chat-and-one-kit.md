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
   (`Reach::parts`), which knows the delivery, as mentions that overflow a
   message add to it. An edit under way takes, beside the steps it recorded,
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
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+` or `_`, or a sign outside the dashes, bullets, arrows, box drawing, shapes, dingbats and emoji, such as `done = "x"` or `rule = "≈"` | written | refused at load, naming a symbol to give |

### Discord

| What | Before | Now |
| --- | --- | --- |
| JSON members of a request; a preview's headers | sorted; `User-Agent`, `Authorization`, `Content-Type` | Lunarlight's order; `Authorization`, `Content-Type`, `User-Agent` |
| `Content-Type` of a post, an edit, a thread and a pin in a forum | `application/json` | `application/json; charset=utf-8` |
| a new post mentioning no one | `"content": ""` | no such member |
| a post mentioning no role | `"roles": []` in `allowed_mentions` | no such member, which mentions none either |
| a post with an empty text | `"description": ""` | no such member |
| a webhook's post with no button | `?wait=true&with_components=true` | `?wait=true` |
| a post with a blank title | a blank title | the project's name |
| a thread's name longer than 100 characters (a title may have 256) | refused by Discord | cut to 100, ending with an ellipsis |
| a thread's name that says nothing | refused by Discord | the title, or else the project |
| a control character in a thread's name | sent | left out |
| links and buttons past 25 | refused by Discord | the links past them shown after the mentions |
| a link that is no `http` or `https` address | a button Discord refuses | no button; shown after the mentions |
| a post's own link that is no `http` or `https` address | refused by Discord | refused before Discord is asked |
| a URL holding a character no URL holds | written as given | percent-encoded |
| a scheme written `HTTPS:` in a post's link | written as given | lower case |
| mentions longer than 2000 characters, or of more than 100 roles or 100 users | refused by Discord | the ones past them in messages of their own after the text |
| a role mentioned twice in one route | written twice | written once |
| a crosspost, or a thread opened from a message, that Discord says was done already (40033, 160004) | refused | done |
| a thread opened, or a crosspost taken, whose answer holds no id | refused | done, with the id the message gives it |
| posts, pins or threads read back in an answer that is not a list | read as none, so an announcement could be posted again | refused: "Discord's answer could not be read" |
| a pinned forum post whose first message is gone | refused, and nothing unpinned | passed over |
| a recorded thread or an earlier pin that is no Discord id | sent, encoded | refused |
| a `channel` that is no Discord id | sent, encoded | refused: "Discord: the channel, the room or the topic is not one the vendor names" |
| a `channel` that names nothing, `..`, read back | refused once Discord said who the bot is | refused before anything is asked |
| marks in an embed after a message's first | read | not read; herald writes one embed |
| an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
| what Discord says of a refusal that is not JSON | not said | said, with credentials withheld |
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+` or `_`, or a sign outside the dashes, bullets, arrows, box drawing, shapes, dingbats and emoji, such as `done = "x"` or `rule = "≈"` | written | refused at load, naming a symbol to give |

### Matrix

| What | Before | Now |
| --- | --- | --- |
| JSON members of a message; a preview's headers | sorted; `Authorization`, `User-Agent`, `Content-Type` | Lunarlight's order; `Authorization`, `Content-Type`, `User-Agent` |
| `Content-Type` of a message, an edit, a redaction and the room's pins | `application/json` | `application/json; charset=utf-8` |
| a post, or an edit's new content, mentioning no one | `"m.mentions": {"user_ids": []}` | `"m.mentions": {}`, which mentions no one either |
| the text of a post's link | `…#herald-…` | `…#` and a zero-width space before `herald-…`; where it leads is unchanged |
| a post's link holding a character no URL holds, such as a space, `"`, `'`, `(`, `<` or one outside ASCII | as written in `body`, percent-encoded in the HTML | percent-encoded in both |
| a scheme written `HTTPS:` in a post's link | written as given | lower case |
| a post's link to `matrix.to`, whose target is its fragment, which the marks replace | a link | its text, unlinked, as Matrix's markup writes every `matrix.to` link |
| a post with a blank title | a blank title | the project's name |
| a title holding a tab or a run of spaces | as written | one space; none at either end |
| a message past a post's parts and the messages mentioning after them, which herald never plans | an empty message | refused: "Matrix: the thread has no message of that index" |
| an edit whose content passes 57,344 bytes | sent whole, and refused by the homeserver past 65,536 | its fallback the text alone, without HTML, shortened where it must be |
| an edit of a message that only mentions users, past 57,344 bytes | sent whole, and refused by the homeserver past 65,536 | its fallback the mark of an edit, `*` and a space, alone |
| a user named twice | mentioned twice | mentioned once |
| a user id longer than 255 bytes | mentioned | not mentioned |
| what the homeserver says of a refusal | `M_FORBIDDEN text` | `M_FORBIDDEN: text`, with credentials withheld |
| an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
| an answer with `M_LIMIT_EXCEEDED` under a status other than 429 | refused | a wait |
| a redaction's transaction | `{key}.redact.{part}.{digest of the event}` | Lunarlight's, drawn from the event; a redaction retried across the upgrade is sent again, which removes nothing more |
| the room's pinned events in a success that cannot be read whole: not JSON, `pinned` no list, an entry no text, or a member named twice | read as none or in part, so a pin wrote over the pins others made | refused: "the homeserver's list of the room's pinned events could not be read, so herald changes no pin in it" |
| a page of the room's timeline that cannot be read: not JSON, no `chunk`, a member named twice, or nested deeper than 64 | read as none, so an announcement could be posted again | refused: "Matrix's answer could not be read" |
| a page of the room's timeline past 4 MiB, the room's pinned events past 64 KiB (some 1,400 pins), or an earlier pin's event past 64 KiB as the homeserver gives it | read, up to 32 MiB | not read, as no answer: no pin is changed and the step is taken again |
| an event of the bot's own with no `body`, or whose id is not one Matrix gives | read back | not read; herald writes neither |
| a pinned event that carries the route's mark and no post's marker | unpinned as the route's | kept; herald writes both marks |
| an earlier pin that is no event id | looked up; an empty one or a dot segment refused the unpin | passed over, unasked |
| a recorded event id holding `"` or `\` | sent, encoded | refused |
| a `room` holding a character outside printable ASCII, or longer than 255 bytes | sent, encoded | refused at load: "… is not a room id" |
| a `room` that names nothing, `..`, read back | refused once the homeserver said who the bot is | refused before anything is asked |
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+` or `_`, or a sign outside the dashes, bullets, arrows, box drawing, shapes, dingbats and emoji, such as `done = "x"` or `rule = "≈"` | written | refused at load, naming a symbol to give |

### Slack

| What | Before | Now |
| --- | --- | --- |
| JSON members of a message without buttons; a preview's headers | sorted; `User-Agent`, `Authorization`, `Content-Type` | Lunarlight's order; `Authorization`, `Content-Type`, `User-Agent` |
| each `mrkdwn` section of a post | `verbatim` left out, which is `false` | `"verbatim": true` |
| an address in a post's text its Markdown does not write as a link: a host with no scheme, such as `example.org/a`, a scheme other than `http` and `https`, one in raw HTML, one in a body whose Markdown cannot be read | plain text Slack may link itself | plain text Slack leaves as it is |
| a channel's name in a post's text, such as `#general` | plain text Slack may link to the channel | plain text Slack leaves as it is |
| an edit | `unfurl_links` and `unfurl_media` sent, no `metadata` | neither sent; the post's own marks sent again as its `metadata` |
| a scheme written `HTTPS:` in a post's link | written as given | lower case |
| a post's link longer than a section's 3,000 characters | sent, past what Slack documents a section to hold | refused: "Slack: a piece of the post that is never cut is longer than a message may be" |
| a post with a blank title | a blank title | the project's name |
| a title holding a tab or a run of spaces | as written | one space; none at either end |
| a member named twice | mentioned twice | mentioned once |
| mentions that fill a section to exactly 3,000 characters | the last of them in the next message | all in that section |
| `ratelimited`, or an error of Slack's own (`fatal_error`, `internal_error`, `request_timeout`, `service_unavailable`), answered with 200 | refused | a wait, as the config gives it |
| an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
| a refusal under another status than 200 that names the scope the token lacks | the scope not said | said |
| `"ok": false` with no error | "Slack refused it: an unnamed error" | "Slack's answer could not be read" |
| a success of the Web API that says no `"ok": true`, such as a proxy's page | a post, a pin or a deletion taken as done | refused: "Slack's answer could not be read" |
| an answer whose `ts` is not written as a timestamp of Slack's | recorded | refused: "Slack's answer holds no message timestamp" |
| what Slack says of a refusal that is no code of its own | as sent | with credentials withheld |
| a page of the channel, of a thread or of the pins that cannot be read: not JSON, no list, a member named twice, or nested deeper than 64 | read as none, so an announcement could be posted again | refused: "Slack's answer could not be read" |
| such a page past 4 MiB | read, up to 32 MiB | not read, as no answer: the step is taken again |
| a recorded message or an earlier pin that is no timestamp of Slack's | sent | refused |
| who may read a channel, where Slack's answer leaves out `is_archived` | read | not read, so no advisories section is sent there |
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+` or `_`, or a sign outside the dashes, bullets, arrows, box drawing, shapes, dingbats and emoji, such as `done = "x"` or `rule = "≈"` | written | refused at load, naming a symbol to give |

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
  place of its URL, and a cut made before a bot has its token; on Discord, a
  forum post named apart from its title, a button's id naming a project
  outside ASCII, a webhook's edit that keeps its buttons, the server a
  channel is in, and a line told as a message or a reply; on Matrix, a line
  told in a post's thread, the commands a member sends and herald's answers
  to them, a redaction under herald's own transaction, and messages that
  mention whom a post has no room for; on Slack, a preview that names a
  webhook's secret in place of its URL, the subscribe button, whose value is
  a project's name, the confirm dialog of a button that acts, a line told in
  a post's thread, the commands and presses members send and herald's
  answers to them, and Socket Mode.
- On Matrix, herald checks that the room's pinned events it read are the
  whole list before it writes the list back, as Lunarlight reads a list it
  cannot read as one with no pins; and it reads past a page of the
  timeline that holds no event while the homeserver names a page before
  it.
- On Slack, herald counts a message as its own by its app beside its bot
  (ADR-0011), as Lunarlight reads the bot alone: it asks `bots.info` for the
  app, and keeps of each page Lunarlight reads the messages that name it.
- Slack's answer to a message repeats the message, and Lunarlight reads 64
  KiB of an answer; herald reads the whole and hands Lunarlight whether
  Slack took it and its timestamp, so a post is recorded however long its
  answer is.
