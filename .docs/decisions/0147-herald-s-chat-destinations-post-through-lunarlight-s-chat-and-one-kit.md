# ADR-0147: herald's chat destinations post through Lunarlight's chat and one kit

**Status:** Accepted; decisions 6 and 7 added on 2027-01-01; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to the chat destinations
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
6. **A Mastodon status is written by herald, and all else there through
   Lunarlight.** Lunarlight deletes a status, and reads the refusals, whose
   the token is, the account's statuses page by page, whether the account
   is locked and what the server allows of a status. herald writes the
   request that posts or edits one, as Lunarlight takes no text that is
   written already, and its own cut changes what a status reads:
   - it counts a grapheme where herald counts a character, and each address
     in the text as its length and 23 more, so a text holding an emoji of
     two characters or an address is cut elsewhere;
   - it folds the spaces of a title and of a content warning, and refuses a
     link holding a character past ASCII, a space, `<` or `>`, or a scheme
     in capitals;
   - an edit with no content warning sends an empty `spoiler_text`, which
     herald leaves out.

   herald also keeps two readings. The id and the page of a status the
   server took are recorded as it gives them, as Lunarlight drops an id of
   another shape and a status read as refused is sent again. And a post is
   known by its last link alone, its own, where Lunarlight reads the first
   link that carries a marker, which may be one in the text to another
   announcement.
7. **A Matrix command is answered through Lunarlight, and read by herald.**
   Lunarlight writes each message of an answer and the button it carries,
   asks for herald's account and the answer a `done` or a `confirm` replies
   to, and believes that answer only where herald's account sent it in that
   room. herald words the answer, cuts it, and hands each part over on its
   own, so an answer holds as many as it has. It names each message's
   transaction itself, `herald.{digest of the event}.{part}`, as Lunarlight
   draws one of its own, and an answer sent again must be the same message.

   herald reads what a homeserver pushes and what a sync answers, and asks
   the sync:
   - Lunarlight reads a transaction, or a sync, whole or not at all, and
     refuses one that nests deeper than 64. Matrix bounds an event's size and
     not its nesting, so one member's event would have every other in it
     refused, and a homeserver pushes a refused transaction again. herald
     reads each event by itself, and passes over one it cannot read;
   - it reads a transaction within 1 MiB, where `[server] body` may allow 4;
   - it takes a command at the very start of a message, where herald passes
     over the space before it, and a prefix of at most 64 bytes;
   - its sync waits 30 seconds at most, where `sync_wait` may say more.

   It writes no application service's registration. What herald asks an
   interaction's destination to write, an answer or what a press names, says
   why where it cannot be written (`Interacts`).

## Differences

### Microsoft Teams

| What | Before | Now |
| --- | --- | --- |
| JSON members of a card; a preview's headers | sorted; `User-Agent` before `Content-Type` | Lunarlight's order |
| a part whose card passes 28 KB (80 KB for the bot) | refused | cut into more messages |
| a title and links that alone pass it | refused, naming both sizes | refused: "Microsoft Teams: a piece of the post that is never cut is longer than a message may be: it is …, and may be …" |
| a link past 25 buttons | a button | shown under the text as a link |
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
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^` or `%`, or a character outside ASCII that is no sign, arrow, mathematical operator, shape, dingbat or emoji `lunarlight_markdown` names, such as `done = "x"` or `rule = "€"` | written | refused at load, naming a symbol to give |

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
| a deletion answered 404 naming no code, `0`, or `10015`, a webhook that is not there, as a proxy answers too | done | refused; `10003`, a channel or thread that is not there, is done |
| a recorded thread or an earlier pin that is no Discord id | sent, encoded | refused |
| a `channel` that is no Discord id | sent, encoded | refused: "Discord: the channel, the room or the topic is not one the vendor names" |
| a `channel` that names nothing, `..`, read back | refused once Discord said who the bot is | refused before anything is asked |
| marks in an embed after a message's first | read | not read; herald writes one embed |
| an answer that names its wait in a rate limit header other than `Retry-After` | the config's wait | the wait it names |
| what Discord says of a refusal that is not JSON | not said | said, with credentials withheld |
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^` or `%`, or a character outside ASCII that is no sign, arrow, mathematical operator, shape, dingbat or emoji `lunarlight_markdown` names, such as `done = "x"` or `rule = "€"` | written | refused at load, naming a symbol to give |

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
| the room's pinned events answered with 404 and no `M_NOT_FOUND`, as by what is no homeserver | read as none | refused as any other 404 |
| a redaction answered 404 naming no `errcode`, or `M_UNRECOGNIZED`, as by what is no homeserver | done | refused as any other 404 |
| each page of `read_back` | one request, for 100 events | up to seven, for 15 events each, so a page is read however long its events are |
| a page of the room's timeline that cannot be read: not JSON, no `chunk`, a member named twice, or nested deeper than 64 | read as none, so an announcement could be posted again | refused: "Matrix's answer could not be read" |
| a page of the room's timeline past 4 MiB, or the room's pinned events past 1 MiB (some 22,000 pins) | read, up to 32 MiB | not read, as no answer: no pin is changed and the step is taken again |
| an event of the bot's own with no `body`, or whose id is not one Matrix gives | read back | not read; herald writes neither |
| a pinned event that carries the route's mark and no post's marker | unpinned as the route's | kept; herald writes both marks |
| an earlier pin that is no event id | looked up; an empty one or a dot segment refused the unpin | passed over, unasked |
| a recorded event id holding `"` or `\` | sent, encoded | refused |
| a `room` holding a character outside printable ASCII, or longer than 255 bytes | sent, encoded | refused at load: "… is not a room id" |
| a `room` that names nothing, `..`, read back | refused once the homeserver said who the bot is | refused before anything is asked |
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^` or `%`, or a character outside ASCII that is no sign, arrow, mathematical operator, shape, dingbat or emoji `lunarlight_markdown` names, such as `done = "x"` or `rule = "€"` | written | refused at load, naming a symbol to give |

### Slack

| What | Before | Now |
| --- | --- | --- |
| JSON members of a message without buttons; a preview's headers | sorted; `User-Agent`, `Authorization`, `Content-Type` | Lunarlight's order; `Authorization`, `Content-Type`, `User-Agent` |
| each `mrkdwn` section of a post | `verbatim` left out, which is `false` | `"verbatim": true` |
| an address in a post's text its Markdown does not write as a link: a host with no scheme, such as `example.org/a`, a scheme other than `http` and `https`, one in raw HTML, one in a body whose Markdown cannot be read | plain text Slack may link itself | plain text Slack leaves as it is |
| a channel's name in a post's text, such as `#general` | plain text Slack may link to the channel | plain text Slack leaves as it is |
| an edit | `unfurl_links` and `unfurl_media` sent, no `metadata` | neither sent; the post's own marks sent again as its `metadata` |
| a scheme written `HTTPS:` in a post's link | written as given | lower case |
| a post's link longer than a section's 3,000 characters | sent, past what Slack documents a section to hold | refused: "Slack: a piece of the post that is never cut is longer than a message may be: it is …, and may be …" |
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
| a `symbols` entry that is a letter, a digit, ASCII punctuation other than `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^` or `%`, or a character outside ASCII that is no sign, arrow, mathematical operator, shape, dingbat or emoji `lunarlight_markdown` names, such as `done = "x"` or `rule = "€"` | written | refused at load, naming a symbol to give |

The owner accepted every difference above on 2026-12-26, and those across the
destinations on 2026-12-29, but for what doctor says of a bot that is timed
out, on 2026-12-30.

### Across the destinations

Every destination below refuses a webhook secret that holds no `https` URL,
or plain `http` to this machine, before its vendor is asked, and so one with
a login or a fragment: "…: the URL is not https, or plain http to this
machine, or has a login or a fragment".

| Destination | What | Before | Now |
| --- | --- | --- | --- |
| Teams | a `conversation` that is empty or a dot segment | "the route's conversation is empty or a dot segment, …" | "Microsoft Teams: the channel, the room or the topic is not one the vendor names" |
| Teams | a preview's headers for a bot | `Authorization` first | `Authorization` last |
| Slack | the subscribe button and the buttons that act, on one post | two `actions` blocks | one |
| Slack | a line told in a post's thread | no `unfurl_links` and `unfurl_media` | both `false` |
| Slack | an answer of `bots.info` about another bot than the one asked for | its app read | not read: "Slack did not say which app the bot belongs to" |
| Slack | a button that acts whose confirm text passes 300 characters, or a label 75 | refused by Slack | refused before Slack is asked |
| Slack | a line told about a message whose recorded id is no timestamp | sent | refused |
| Discord | a line told as a reply | `message_reference` names the message | and says `"fail_if_not_exists": false`, so it is posted where the message is gone |
| Discord | a line told past 2000 characters | refused by Discord | refused before Discord is asked |
| Discord | a forum's pins, where Discord's answer about the forum leaves out its own id or gives a server that is no Discord id | the pins looked up | refused: "Discord's answer could not be read" |
| Discord | the URL a preview shows for a webhook's edit or deletion | the secret's name, then the path and query | the secret's name |
| Discord | a `channel` that is empty or a dot segment, read back, unpinned or crossposted | "the Discord id in the request's path is empty or a dot segment, …" | "Discord: the channel, the room or the topic is not one the vendor names" |
| Discord | doctor, where the server, the channel or the member cannot be judged | "Discord did not say what one of the bot's roles may do", or "… what the channel lets the bot do" | "Discord's answers did not say what the bot may do there" |
| Discord | doctor, for a bot that is timed out | nothing of the time-out | "the bot is timed out in the channel's server until …, so herald can only view the channel and read its history until then; end the bot's time-out in the server", beside each permission its roles do not give it |
| Slack, Discord, Matrix | a page of a channel's messages, or its pinned ones, that holds something else where its list belongs | read as holding none | not read, so nothing is taken as not posted yet |
| Discord | who may view a channel, where Discord's answer leaves out the server's owner, a role's position, or the server an onboarding is of | read | not read, so no advisories section is sent there |
| Discord | a channel every member may view, or a thread | told so before the server's onboarding is asked for | told so once it is; where Discord refuses it, "Discord would not say who may view the channel, …" |
| Discord | doctor, for a route that mentions a role or offers an opt-in one | the roles read with the server | the server's roles asked for, one request more; where Discord refuses them, "herald does not check the roles the route names: …" |
| Discord | doctor, for an opt-in role that is `@everyone` or an integration's own | nothing said | "the opt-in role … is every member's or an integration's own, so no member can be given it; name a role made for subscribers" |
| Discord | doctor, for a channel Discord's answer does not describe | that advisories are withheld | and that the bot's permissions are not checked |
| Matrix | `Content-Type` of a line told in a post's thread | `application/json` | `application/json; charset=utf-8` |
| Matrix | a line told whose content passes 57,344 bytes | sent, and refused by the homeserver past 65,536 | refused before it is asked |
| Matrix | a `room` that is empty or a dot segment, pinned, unpinned, redacted or read back | "the Matrix id in the request's path is empty or a dot segment, …" | "Matrix: the channel, the room or the topic is not one the vendor names" |

### Mastodon

| What | Before | Now |
| --- | --- | --- |
| a deletion's headers in a preview | `User-Agent` before `Authorization` | `Authorization` before `User-Agent` |
| a deletion the server took, its answer holding no id | refused: "Mastodon's answer holds no id" | done |
| what the ledger records of a deletion | the id and the page the answer names | neither |
| a recorded status id, or the account's, of 65 to 255 characters | refused | taken |
| what the server says of a refusal in `error` | as sent | with credentials withheld, and its first 200 characters |
| a refusal whose answer holds no `error` text, such as a proxy's page | what it says left out | its first 200 characters, with credentials withheld |
| an answer that names its wait in `RateLimit-Reset` or `X-RateLimit-Reset-After`, or in `X-RateLimit-Reset` as seconds or an HTTP date | the config's wait | the wait it names |
| an answer of 408 | refused | a wait: the one it names, or the config's `outage` |
| an answer of 403 with a `Retry-After`, or that says no request is left | refused | a wait: the one it names, or the config's `limited` |
| an answer of 501 that names a wait | the wait it names | the config's `outage` |
| a page of the account's statuses that cannot be read: not JSON, no list, a member named twice, or nested deeper than 64 | read, or read as none, so an announcement could be posted again | refused: "Mastodon's answer could not be read" |
| such a page past 4 MiB, or the token's account past 1 MiB | read, up to 32 MiB | not read, as no answer: the step is taken again |
| a status read back whose id is not 1 to 255 ASCII letters, digits, `-` and `_` | read back | not read |
| the page of a status read back that is no `http` or `https` address in ASCII | recorded | not recorded |
| a post whose text links to another herald announcement, or a reply that does, where that announcement is looked for | taken for it, so that one was not posted | not taken for it |
| the token's account in an answer with a member named twice or nested deeper than 64 | read | refused: "Mastodon did not say which account the token is" |
| who may read a `private` route, where the server's answer names the account no id, or cannot be read as above | read from `locked` | not read, so no advisories section is sent there |
| doctor, where the server says a status holds 0 characters, or its limits cannot be read as above or pass 1 MiB | the limits checked | "the server does not say how many characters a status holds at /api/v2/instance, …" |
| a `server` with a login, a query or a fragment, or plain `http` to a loopback address other than `localhost`, `127.0.0.1` and `[::1]` | asked | refused before it is asked: "Mastodon: the URL is not https, or plain http to this machine, or has a login or a fragment" |
| a token that is empty, holds anything but printable ASCII and spaces, or has a space at an end | not sent, as no answer, and the step taken again; one with a tab inside it sent | refused before the server is asked: "Mastodon: the credential is empty, or holds a character its header cannot carry as it is written" |

### Matrix's commands and presses

| What | Before | Now |
| --- | --- | --- |
| JSON members of an answer, and the headers of it and of what a press reads back | sorted; `User-Agent` before `Authorization` | Lunarlight's order; `Authorization` before `User-Agent` |
| `Content-Type` of an answer | `application/json` | `application/json; charset=utf-8` |
| a `done` or a `confirm` that replies to an id Matrix gives no message, or whose sender's id names no server or is not printable ASCII | refused: "the message … replies to cannot be read: …" where the homeserver does not find it, or taken | refused: "give … as a reply to herald's answer" |
| a `done` or a `confirm` that replies to herald's answer, where the homeserver names another event, room or type than was asked for, or its answer names a member twice or nests deeper than 64 | taken | refused: "… replies to a message that is not herald's answer" |
| a transaction, or a sync, holding an event that nests deeper than 128 or is otherwise not read | refused whole, with every command in it, and pushed or synced again | that event passed over, and the others read |
| herald's account, in an answer that names a member twice or nests deeper than 64, or an id that is no Matrix user's | read | refused: "the homeserver did not say which account the token is" |
| herald's account, answered with a success other than 200 | refused: "the homeserver did not say which account the token is" | read |
| what the homeserver answers a message herald sent, or the question of its account, past 1 MiB, or the message a press replies to, past 4 MiB | read, up to 32 MiB | not read, as no answer: logged, and a press refused: "herald could not read what your press names; try again later" |
| an answer to a message whose id, or whose thread's, is none Matrix gives | sent | not sent, and logged: "Matrix: an id is not one the vendor gives or writes" |
| an answer in a room whose id passes 255 bytes or is not printable ASCII | sent | not sent, and logged: "Matrix: the channel, the room or the topic is not one the vendor names" |
| an answer, or what a press reads back, where the access token is empty, holds anything but printable ASCII and spaces, or has a space at an end | not sent, and logged as a request no connection sends; one with a tab inside it sent | not sent, and logged: "Matrix: the credential is empty, or holds a character its header cannot carry as it is written" |
| an answer, or what a press reads back, where `homeserver` has a login, a query or a fragment, or is plain `http` to a loopback address other than `localhost`, `127.0.0.1` and `[::1]` | asked | not sent, and logged: "Matrix: the URL is not https, or plain http to this machine, or has a login or a fragment" |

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
- What Lunarlight does not do stays in herald until it does: on Teams, a
  card that only mentions members; on Discord, a button's id that holds a
  space; on Matrix, the commands a member sends, as decision 7 says, and
  messages that mention whom a post has no room for; on Slack,
  the commands and presses members send and herald's answers to them, and
  Socket Mode; on Mastodon, a status as it is written.
- On Slack, herald counts a message as its own by its app beside its bot
  (ADR-0011), as Lunarlight reads the bot alone: it asks `bots.info` for the
  app, and keeps of each page Lunarlight reads the messages that name it.
