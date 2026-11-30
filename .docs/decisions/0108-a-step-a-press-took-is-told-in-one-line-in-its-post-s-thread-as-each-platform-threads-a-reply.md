# ADR-0108: A step a press took is told in one line in its post's thread, as each platform threads a reply

**Status:** Accepted
**Date:** 2026-11-30

## Context

[ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md)
decision 1 has herald add one line in the post's thread once a press's
step is done, and decision 11 has that line name the presser's forge login
only on private routes or where `act_says_login = true`. It names no way
to reply in a post's thread. A press is answered to the presser alone; the
line is the one thing the rest of the channel sees. An offer holds the
post's channel and message id (ADR-0098 decision 2), which is all a reply
in its thread needs on each platform below.

## Decision

1. **Slack: `chat.postMessage` with `thread_ts` the post's `ts`**, and
   `reply_broadcast` left unset, so the line stays in the thread. Slack
   documents `thread_ts` as "another message's `ts` value to make this
   message a reply", to be the parent's and never a reply's, and
   `reply_broadcast` as `false` where absent; the method needs `chat:write`
   alone, which a bot that posts holds
   ([chat.postMessage](https://docs.slack.dev/reference/methods/chat.postMessage)).
   The post herald made is the parent, as the offer names it.
2. **Microsoft Teams: `POST {serviceUrl}/v3/conversations/{channel}/replyChains/{post}`**,
   the endpoint Microsoft names for in-thread replies in new
   implementations, with the post's activity id as the root
   ([Use threads in channels and one-on-one agent chats](https://learn.microsoft.com/en-us/microsoftteams/platform/bots/how-to/conversations/agent-chat-threads),
   ms.date 2026-11-17). Microsoft marks that page's threading as a
   preview, and a Teams route already turns `replyChains` on with
   `threads = true`, which doctor names as a preview (ADR-0093): the line
   is posted there where the route says `threads = true`. On a route that
   does not, the owner chose the line as a new message of its own in the
   channel, `act_line = "channel"` where absent,
   `POST {serviceUrl}/v3/conversations/{channel}/activities`
   the Bot Connector's call "to send a message to a conversation that
   isn't a direct reply"
   ([Send and receive messages](https://learn.microsoft.com/en-us/azure/bot-service/rest-api/bot-framework-rest-connector-send-and-receive-messages),
   "Send a (non-reply) message"); `act_line = "thread"` posts through
   `replyChains` anyway, and `act_line = "none"` posts no line, which
   doctor names.
   A `400` naming a chat that does not support threads, or a `404` naming
   the root, is logged and the step stands.
3. **Discord: in the post's thread.** Discord threads a message only by
   starting a thread from it, `POST /channels/{channel}/messages/{message}/threads`
   with a `name` of 1 to 100 characters; "the id of the created thread
   will be the same as the id of the source message", and "a message can
   only have a single thread created from it"
   ([Channel resource, Start Thread from Message](https://docs.discord.com/developers/resources/channel)).
   The line is posted to the channel whose id is the post's,
   `POST /channels/{post}/messages`. Where the route opens a thread for
   each announcement (`thread`), or the channel is a forum whose posts are
   each a thread, that thread exists. Where neither holds, the owner chose
   to start the post's thread, named as the post's pull request, and post
   the line in it, `act_line = "thread"` where absent; `act_line = "reply"` posts the line
   in the channel as a reply, a message carrying `message_reference` with
   the post's `message_id`
   ([Message resource, Replies](https://docs.discord.com/developers/resources/message)),
   and `act_line = "none"` posts no line, which doctor names.
4. **The line, and who it names.** One line for each step a press took,
   in the destination's wording: what was done to the repository's pull
   request, by the presser's forge login where the route is private or
   says `act_says_login = true`, else by "a maintainer". A line that cannot
   be posted is logged; the step it tells of stands, and the press's own
   answer already told the presser.
5. **Matrix** answers in the post's thread already (ADR-0106 decision 3):
   its line is a reply in that thread, as its answers are, a message whose
   `m.relates_to` has `rel_type` `m.thread` and the post's event id
   ([Client-Server API v1.19, Threading](https://spec.matrix.org/v1.19/client-server-api/#threading)).
6. **`act_line` on a route chooses where the line goes**, each platform
   taking only what it can do: `"thread"`, where absent but on a Teams
   route without `threads = true`, where `"channel"` is, in the post's
   thread as above;
   `"channel"`, on Slack the thread reply also shown in the channel
   (`reply_broadcast = true`) and on Teams a message of its own; `"reply"`,
   on Discord a reply in the channel; `"none"`, no line, which doctor
   names. A value the destination cannot post refuses to load, naming
   those it can.

## Alternatives

| Option | Why not |
|--------|---------|
| **Slack `reply_broadcast = true`** | Every step would show in the channel too, which Slack asks to use "sparingly". |
| **Teams through `;messageid=` on `/activities`** | Microsoft keeps it for "existing integrations"; new ones use `/replyChains`, which herald already sends through. |
| **Teams: no line where the route does not thread** | The channel would not see that a button acted; the owner chose a message of its own, and `act_line = "none"` keeps it out. |
| **Discord: a reply in the channel where the post has no thread** | Each step would show in the channel; the owner chose the post's thread, and `act_line = "reply"` gives the reply. |
| **No line** | The channel would not see that a button acted. |

## Consequences

- A Teams route that acts and does not say `threads = true` tells each
  step as a message of its own in the channel unless its `act_line` says
  otherwise.
- A Discord post that has no thread gets one, named as its pull request,
  at the first step a press takes on it, unless its route's `act_line`
  says otherwise.

## Related

- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): the buttons that act; decisions 1 and 11
- [ADR-0093](0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md): Teams `threads` and `replyChains`
- [ADR-0106](0106-a-press-s-sign-in-is-sealed-under-its-destination-s-credential-a-post-offers-queue-and-dequeue-and-a-matrix-command-is-answered-in-its-post-s-thread.md): Matrix answers in the post's thread
