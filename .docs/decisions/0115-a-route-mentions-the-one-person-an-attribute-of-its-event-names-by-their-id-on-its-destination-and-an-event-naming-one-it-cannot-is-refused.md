# ADR-0115: A route mentions the one person an attribute of its event names, by their id on its destination, and an event naming one it cannot is refused

**Status:** Accepted; extends [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md) decision 3 and [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)
**Date:** 2026-12-05

## Context

A route mentions roles the platform keeps, or the subscribers herald
keeps ([ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md),
[ADR-0016](0016-commands-are-carried-every-way-a-destination-offers-and-answered-from-what-herald-keeps.md)).
An app's event often concerns one person: the engineer on call for an
incident, the requester of a deploy. Each platform names that person by an
id of its own, and an app knows the person by a name of its own choosing.
`[people]` ([ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md))
already maps a person to their id on each destination that takes presses.

## Decision

1. **`mentions = { people = "<attribute>" }` on a route** names a text
   attribute ([ADR-0018](0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md))
   whose value is the name of one person of `[people]`. Every kind the
   route takes declares the attribute as text; a kind that does not is
   refused at load at `<route>.mentions.people`.
2. **The person is named by their id on the route's destination**, as
   `[people.<name>] chat` gives it:
   - Discord: `<@id>` in the content after the route's role mentions, and
     `allowed_mentions.users` holding that id alone beside the route's
     roles, so nothing else in the post pings.
   - Slack, Matrix and a Teams bot: mentioned as each mentions a
     subscriber, first, before the route's subscribers, within the room
     the destination keeps for mentions. A Teams mention shows a label,
     so the person's is their `[people]` name where it is letters,
     digits, spaces, `.` and `-`, as a worded mention label is, and the
     numbered `mentioned` label otherwise.
   - Email: `chat` holds the person's address, and the person is mailed a
     message of their own, naming them alone in `To`, after the route's
     recipients' messages; a refusal after a message was sent names them
     by place as `mentions.people[0]`, never by address.
   A destination that names no one person in a post (Mastodon,
   ActivityPub, a herald peer, a Teams Workflows webhook) refuses the
   setting at load, as it refuses another feature it lacks.
3. **`[people.<name>] chat` takes an id on any destination that names a
   person**, checked as the destination checks an id (a Discord snowflake,
   a Slack member id, a Matrix id with its server, a Teams Entra object
   id, an email address), besides one on a destination that takes
   presses. An email address in `chat` is mailed alone; a press is never
   matched by it.
4. **An event naming a person a route cannot mention is refused, never
   announced without them.**
   - The HTTP API answers `422` and keeps nothing of the event, the reason
     logged as a refusal's: the event names no person in the attribute,
     names one `[people]` does not, or names one with no id on the route's
     destination.
   - `herald announce --event --app` and `herald preview --event --app`
     stop with the same reason.
   - An event reaching the route another way stops on the route with the
     reason, as a template that fails stops it.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The attribute holds the platform id** | An app would know each person's id on each platform, and a post could ping anyone the app names. |
| **Announcing without the mention** | The person the event concerns would not be told, and nothing would say so. |
| **`allowed_mentions.parse = ["users"]` on Discord** | Every `<@id>` in a template's text would ping; naming the one id pings only the person. |

## Consequences

**An app names people by the operator's names**, and the operator alone
decides who each name reaches on each platform. The mentioned person's id
or address goes to the destination with the post; their `[people]` name
goes only to Teams, as the label of their mention.

## Related

- [ADR-0004](0004-each-destination-gets-its-own-dialect-limits-and-features.md): a destination's features
- [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md): an app's event
- [ADR-0018](0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md): a kind's attributes
- [ADR-0098](0098-a-chat-user-acts-on-the-forge-only-as-the-person-the-operator-names-signed-in-at-the-forge-through-an-offer-bound-to-its-post.md): `[people]`
- [ADR-0121](0121-an-app-s-event-no-route-takes-is-answered-422-each-route-standing-passed-and-doctor-names-a-declared-kind-no-route-takes.md): an event no route takes
