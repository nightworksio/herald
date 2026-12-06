# Quiet hours

A route holds what comes in its quiet hours and announces it when they
end, as one message or one by one ([ADR-0096](decisions/0096-a-route-holds-what-comes-in-its-quiet-hours-and-announces-it-as-one-when-they-end.md)).

```toml
[destinations.team-slack]
kind = "slack"
token = { secret = "HERALD_SLACK_TOKEN" }
quiet = { between = ["19:00", "08:00"], days = ["mon", "tue", "wed", "thu", "fri"], weekends = true, zone = "Europe/Amsterdam" }

[[routes]]
id = "releases"
sources = ["org"]
destination = "team-slack"
channel = "C0123456789"
template = "night"

[templates.night]
title = "{% if group %}While you were away: {{ events | length }}{% else %}{{ event.title }}{% endif %}"
body = "{% for member in events %}- {{ member.project }}: {{ member.title }}\n{% endfor %}"
```

## Where quiet hours are set

`quiet` on a destination holds for every route to it; `quiet` on a route
wins over its destination's, and `quiet = false` keeps none on that route.
`quiet` is one table or a list of them, each a window:

- `between`: where the window begins and ends, each `"HH:MM"`. It may
  cross midnight; its ends differ.
- `days`: the days it begins on, every day where absent.
- `weekends`: `true` also keeps Saturday and Sunday quiet all day, and the
  window begins on them too, so Friday night runs into Monday morning.
- `zone`: the IANA time zone `between` and `days` are read in, `"UTC"`
  where absent.

Windows that touch or overlap join into one quiet time, which ends when
the last of them ends, at most seven days on. A wall-clock time a change of
offset skips is met once the clock passes it, one it repeats at its first
passing, as a report's window is.

Each window may also give these, and windows that give one give it alike:

- `deliver`: `"one"` (the default) announces what was held as one group
  through the route's template, which reads it as `events` with
  `group.key` set; `"each"` announces each event alone, in the order it
  came, as the route announces every event.
- `most`: how many events one message takes, 50 where absent, from 1 to
  100; the rest go in the next.
- `urgent`: what is never held, `["alert"]` where absent. Each entry is a
  kind, every event of which goes through, or a match written as a
  route's `match` is ([where each event goes](../README.md#where-each-event-goes)), every event
  of which goes through: `urgent = ["alert", { attributes = { severity =
  ["critical"] } }]` holds everything but alerts and critical events. A
  match narrows by something and names no `areas`. A route whose every
  kind is urgent does not load with quiet hours. Quiet hours a preset
  writes keep urgent each kind and match the destination's keep, or
  `alert` where it keeps none; the adopting table gives `quiet` to keep
  fewer.
- `edits`: `"send"` (the default) sends an edit of a post the route made
  before at once; `"hold"` holds it too, and it is sent alone when the
  hours end.

## What is held, and what goes through

After routing and every privacy check, an event that comes inside quiet
hours is held in a record of its own in the store, due when they end, and
`herald status` shows it as `quieted`. An event held again before then
takes its place in that record; a withdrawal of a held event drops it,
and nothing was announced. Withdrawals, pins and housekeeping go through.
herald holds posts itself on every destination: it never hands a post to
a platform's scheduler, so what it holds it can still group, edit,
withdraw and check again.

A group (`group`) that falls due inside quiet hours waits for their end,
unless it holds an urgent member. `until = "calm"` on a group makes it
due once no member came for `calm` ("2m" where absent), and never later
than its window.

## When they end

The first round at or after the end announces what is held. Before it
sends, herald reads each event again as the config takes it then: one
the route no longer takes, or that may no longer reach it, is let go, and
a route the config no longer has has its records forgotten.

- `herald server` wakes when the earliest record it holds falls due.
- A serverless host announces at its platform's next scheduled round.
- `wasi:http`, Spin and Fastly announce at the next
  `POST /herald/round/*`.
- Actions announces at the next scheduled `herald poll` or
  `herald housekeep` run, or the next run for an event.

`herald doctor` says how late each layer announces, and names a report a
window of which begins inside the quiet hours of every route naming it.

## What does not load

- `between` with equal ends, or a time not written `"HH:MM"`.
- A `zone` the build cannot read: every release bundles the IANA
  database (herald-core's `tzdb` feature); a build without it reads
  `"UTC"` alone.
- `deliver = "one"` on a route that announces each project as an actor of
  its own.
- `quiet` on a route to a herald feed or push, which publishes each event
  as an envelope of its own.
- `quiet` on the markers store, which keeps no records; the error names
  the stores that do.
