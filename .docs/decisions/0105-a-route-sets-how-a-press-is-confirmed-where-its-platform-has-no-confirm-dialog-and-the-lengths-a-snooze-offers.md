# ADR-0105: A route sets how a press is confirmed where its platform has no confirm dialog, and the lengths a snooze offers

**Status:** Accepted
**Date:** 2026-11-29

## Context

[ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md)
decision 1 has each button but Review open the platform's confirm dialog
naming the repository, number, short head and what will happen, and has
`"snooze"` snooze a nudge for a day or a week. Slack's button takes a
`confirm` object (docs.slack.dev, block-elements/button-element). Discord's
button has no confirmation field (docs.discord.com, components/reference),
and no confirmation property of Teams' `Action.Execute` was found. A
button acts on one offer, which names no length of its own.

## Decision

1. **`confirm` on a route sets how a press is confirmed where the
   platform has no confirm dialog**, Discord and Microsoft Teams:
   - `"sign-in"`, where absent: the sign-in answer names the repository,
     the number, the short head (its first seven characters) and what will
     happen, and pressing its Done button confirms;
   - `"answer"`: a press is first answered, to the presser alone, with the
     same names and a Confirm button, whose press starts the sign-in;
   - `"none"`: the sign-in answer gives the code and the forge's page alone.
   Every press but Review signs in (ADR-0098 decision 4), so a Done press
   always follows the sign-in answer. A Slack route opens Slack's own
   confirm dialog and refuses `confirm`.
2. **`snooze` on a route lists the lengths a snooze offers**, one button
   for each, labelled "Snooze" and the length in words: `["1d", "7d"]`
   where absent, "Snooze a day" and "Snooze a week". It holds one to three
   lengths, each once, each whole hours from "1h" to "30d". Three keep a
   post's buttons within one row of Discord's five beside Re-run and
   Review; "30d" is the longest an offer lasts (`offer_lasts`), so no
   snooze is longer than the longest offer a button can carry. Each
   length's offer holds its length, so a press still names only an offer.
   A route that offers no snooze refuses `snooze`.
3. **This supersedes** ADR-0098 decision 1 in part: where the platform has
   no confirm dialog, the route's `confirm` holds, and a snooze lasts the
   lengths its route's `snooze` lists.

## Alternatives

| Option | Why not |
|--------|---------|
| **One fixed confirmation on Discord and Teams** | An operator could not choose a separate step before the sign-in, or none. |
| **One snooze button, its length a route setting** | A presser could not choose the length at the press. |
| **One snooze button opening the platform's select** | Each platform's select is a component of its own, and a select's value is not bound to an offer. |

## Consequences

- A Discord or Teams press is confirmed as its route says, the sign-in
  answer by default.
- A nudge post carries one snooze button for each length its route lists.

## Related

- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): the buttons that act; decision 1 superseded in part
- [ADR-0056](0056-a-board-keeps-one-post-of-a-report-and-a-rule-nudges-each-pull-request-past-its-stages.md): nudges
