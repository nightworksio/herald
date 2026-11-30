# ADR-0107: A Teams press whose answer carries a button is answered with a card shown to its presser alone in place of the post's

**Status:** Accepted
**Date:** 2026-11-30

## Context

[ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md)
decision 4 finishes every press but Review with a Done press on the
sign-in answer, and
[ADR-0105](0105-a-route-sets-how-a-press-is-confirmed-where-its-platform-has-no-confirm-dialog-and-the-lengths-a-snooze-offers.md)
decision 1 puts a Confirm button on an answer where the route's `confirm`
is `"answer"`. herald answers a Teams press in the reply to the
`adaptiveCard/action` invoke itself, as a message the presser alone is
shown, and such a message carries no button, so a Teams route offered
Review alone.

Microsoft's Universal Action Model lets that reply be an Adaptive Card:
status 200 with `application/vnd.microsoft.card.adaptive` is "an Adaptive
Card that the client should display in place of the current one"
([Universal Action Model](https://learn.microsoft.com/en-us/adaptive-cards/authoring-cards/universal-action-model),
"Response format"). For user-specific views Microsoft says "The User
Specific Card returned by the bot is sent only to the specific client that
requested for it", and that a switch to another client fetches the card
again only through `refresh`
([User Specific Views](https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/universal-actions-for-adaptive-cards/user-specific-views),
ms.date 2026-10-01). A card holding `Action.Execute` names version 1.5
([Work with Universal Actions](https://learn.microsoft.com/en-us/microsoftteams/platform/task-modules-and-cards/cards/universal-actions-for-adaptive-cards/work-with-universal-actions-for-adaptive-cards),
"Schema for Universal Actions for Adaptive Cards").

## Decision

1. **A Teams press whose answer carries a button is answered with an
   Adaptive Card**, the invoke's reply `{"statusCode": 200, "type":
   "application/vnd.microsoft.card.adaptive", "value": <card>}`, which
   Teams shows the presser's client in place of the post's card. The
   card's body is the answer: the sign-in answer, which names the
   repository, the number, the short head and what will happen as
   ADR-0105 decision 1 has it, or the Confirm answer, which names the
   same. Its one action is the answer's button, an `Action.Execute`
   titled as the destination words Done or Confirm, its `verb` the
   button's id (ADR-0098 decision 2).
2. **Every other answer to a Teams press stays a message**, the presser
   alone shown it, and the card the presser sees is left as it is: a
   Done press that finds the sign-in unfinished leaves Done to press
   again, and the step's outcome leaves the card holding Done, whose
   next press is told the offer is in hand.
3. **A Teams bot offers every button**: `act` on a Teams route takes
   `rerun`, `snooze` and `queue` as on Discord, and `confirm` holds on a
   Teams route as ADR-0105 decision 1 says.
4. **No `refresh`.** The card names no `refresh` and no `userIds`, so
   Teams asks herald for no card on its own: the answer card is the
   reply to the presser's own press alone.

## Alternatives

| Option | Why not |
|--------|---------|
| **Teams keeps Review alone** | A Teams channel could not re-run, snooze or queue. |
| **A message for every answer, its Done a link** | A link cannot carry a verified press. |
| **A card for every answer** | An answer with no button would take the Done of the presser's card away while its sign-in is unfinished. |
| **A `refresh` naming the presser** | herald would edit the post for each press to add the presser's id, and every member's client would load the post again. |

## Consequences

- A Teams presser sees the answer card in place of the post's card on the
  client they pressed from; another of their clients shows the post's
  card, whose button starts a sign-in again.
- Not tried against a Teams tenant: that other members keep seeing the
  post's card, how long Teams keeps the answer card (Microsoft names 50
  cards a user), and how the card shows on mobile.

## Related

- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): the buttons that act
- [ADR-0105](0105-a-route-sets-how-a-press-is-confirmed-where-its-platform-has-no-confirm-dialog-and-the-lengths-a-snooze-offers.md): how a press is confirmed
- [ADR-0093](0093-a-teams-destination-posts-by-workflow-webhook-or-as-a-bot-in-every-cloud-and-the-bot-takes-commands.md): the Teams bot
