# ADR-0106: A press's sign-in is sealed under its destination's credential, a post offers Queue and Dequeue, and a Matrix command is answered in its post's thread

**Status:** Accepted
**Date:** 2026-11-30

## Context

[ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md)
decision 4 keeps a press's device code sealed for its `expires_in` alone
and names no key it is sealed under. Its decision 1 has `"queue"` add a
pull request to a merge queue or remove it, and names no button for
either. It has Matrix, which has no buttons, take `!herald rerun`,
`!herald queue`, `!herald dequeue` and `!herald snooze 1d` as replies to
herald's post, while answers go to the presser alone and every press but
Review signs in and is finished by a Done press; a Matrix room has no
answer one member sees alone (ADR-0016 decision 7) and no button.

## Decision

1. **A press's device code is sealed under the credential of the
   destination the press was made on**, the secret herald reaches it with
   (a Slack or Discord bot's token, for one): AES-256-GCM under a
   key derived for the purpose `herald press sign-in`, bound to the offer,
   the presser's platform id and the code's expiry. A sealed code a store
   leaks opens only with that credential, and only for that offer and
   presser.
2. **`"queue"` in a route's `act` offers two buttons, Queue and
   Dequeue**, on the post of a pull request whose repository has a merge
   queue taking a chat gesture (`enter = { chat = true }`, ADR-0098
   decision 6), and on no other post. Queue records a chat gesture that
   queues the pull request, refused where one queues it already; Dequeue
   records one that takes it out, refused where none queues it.
3. **A Matrix command is answered in its post's thread.**
   `!herald rerun`, `!herald queue`, `!herald dequeue` and
   `!herald snooze <length>`, given as a reply to herald's post or in its
   thread, name the offer of that post for the verb; a snooze names the
   offer of the length given, which must be one the route's `snooze` lists
   (ADR-0105). herald answers as a reply to the command, in the post's
   thread, with what every other platform answers the presser alone: the
   repository, number, short head, what will happen, the device code and
   the forge's page.
   - The presser finishes with `!herald done`, given as a reply to that
     answer by the Matrix id that gave the command; one from another id is
     refused.
   - The code shown in the room is useless to every other member: a member
     who signs in with it yields their own login, which is not the
     presser's `[people]` login, so the press is refused (ADR-0098
     decision 4) and nothing is done.
4. **This supersedes** ADR-0098 decision 1 in part: `"queue"` is two
   buttons, and a Matrix command's answers are given in its post's thread,
   not to the presser alone.

## Alternatives

| Option | Why not |
|--------|---------|
| **The store's `key` seals a press's code** | A store's key opens every record it seals; the destination's credential opens only codes of presses made on it. |
| **A secret of its own, such as `[people] key`** | One secret more for the operator to make and rotate, for a code that lasts at most 15 minutes. |
| **One button adding or removing as the pull request stands** | Its label could not say what a press will do without a read at each post, and Matrix keeps two commands. |
| **A direct room with the presser for each Matrix command** | herald would open a room per press, and a member's client may hold an invitation back. |
| **No Matrix command that signs in** | A Matrix room could only offer Review. |

## Consequences

- Rotating a destination's credential leaves the codes sealed under the old one unopened: those sign-ins are started again.
- A post whose repository has no chat queue carries no Queue or Dequeue.
- A Matrix room sees the code and the answer of every press made in it, and only the presser can finish one.

## Related

- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): the buttons that act; decision 1 superseded in part
- [ADR-0105](0105-a-route-sets-how-a-press-is-confirmed-where-its-platform-has-no-confirm-dialog-and-the-lengths-a-snooze-offers.md): the lengths a snooze offers
- [ADR-0016](0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md): Matrix answers in a thread
- [ADR-0087](0087-a-pull-request-a-writer-queues-goes-to-its-forge-s-merge-queue-or-herald-s-own-proves-it-on-its-base-and-merges-it.md): merge queues and gestures
