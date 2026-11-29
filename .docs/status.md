# What herald did: the activity record and `herald status`

Every store that keeps records keeps one record a UTC day of what herald
did ([ADR-0099](decisions/0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)):
each event a run announced and what each route did with it, each press of
a button that acts ([pulls](pulls.md#buttons-that-act)), and each request
to a source's or a GitHub App's webhook, an app, a destination's
interactions or herald's inbox that was refused because its signature did
not hold or it replayed one already taken. A peer's requests are kept in
its own audit, which `herald peer log` reads ([federation](federation.md)).

## What an entry holds

An entry is a closed list of fields, and herald refuses to read one that
holds any other:

| Entry | Fields |
|-------|--------|
| every entry | `at`, the time; `run`: `announce`, `poll`, `round` (a scheduled round a server or host runs) or `server` |
| an event | `source`, `identity`, `kind`, `project`, `visibility` where the source says, and for each route its `route`, `outcome` and `steps`, how many steps that run landed |
| a press | `destination`, `workspace`, `chat` (the presser's id), `verb`, `login` (the presser's login the operator names), `pull` (`host`, `repository`, `number`, `head`) and `answer` |
| a refused request | `to`, the config's name for what it was sent to, and `why`: `unverified` or `replay` |

A route's outcome is `sent`, `already`, `unedited`, `skipped` with `why`,
`gathered` with `due`, `held` with `until` (another run holds it), `sealed`
with `stopped`, or `stopped` with `reason`, the kind of stop alone:
`retry-after`, `refused`, `unreachable`, `unread`, `store`, `template`,
`marker`, `offer`, `proof`, `source`, `rate-limited` or `limit`. An event
no route took holds no route. A press's answer is `given`, `unknown`,
`destination`, `workspace`, `post`, `expired`, `unpeopled` or
`unavailable`.

No entry holds an event's title, body or links, what a destination
answered, a token or a request's body. A skipped route's `why` is cut to
256 bytes.

## Its bounds

- `[store] activity = { most = N }` keeps at most N entries a day (2000
  where absent, from 1 to 10000), and the rest are counted. A day also
  keeps no more than one record of the store holds: an entry of an event
  one route took takes about 320 bytes in a sealed record, so a
  `repo-variables` record holds about 150, `deno-kv` about 200,
  `dynamodb` about 1250, a branch about 3100 and `d1` or a Durable Object
  about 6250; `herald doctor` says where a store's records hold fewer than
  `most`.
- `[store] keep_activity` keeps each day for this long, "14d" where
  absent and at most "365d"; housekeeping forgets older days.
- `[store] activity = false` keeps none. The `markers` store keeps none.

An entry that cannot be written, as the store refused it or the day kept
changing past `[store] attempts`, does not stop the run: what the run sent
stands, and its output and log say once that the entry was not kept.

## `herald status`

`herald status` prints each entry newest first, one line for each route of
an event:

```text
2027-01-15T08:00:00Z poll gate release github.com/1/v1.2.0 of widget: chat sent (1 landed)
2027-01-15T08:00:00Z poll gate release github.com/1/v1.2.0 of widget: mail stopped: unreachable
2027-01-15T09:00:00Z server review pressed on team by U0123456789 of github.com/acme/widget#7: given
```

- `--since` takes a day (`2027-01-15`), a time in RFC 3339 or a length of
  time ago (`7d`).
- `--route`, `--source` and `--outcome` narrow what is printed: a route
  or a source shows events alone, and `--outcome` takes any outcome above,
  `unrouted` for an event no route took, a press's answer, or `unverified`
  or `replay`.
- `--format json` prints `{"entries": [...], "withheld": N, "uncounted": N}`.
- An event of a private or internal repository, one whose visibility is
  not known, and every press are withheld and counted unless `--private`
  or `[cli] private` says the output is private
  ([ADR-0069](decisions/0069-herald-s-commands-withhold-private-repositories-rows-unless-their-output-is-said-private.md)).
- `--summary` also appends the public entries to `$GITHUB_STEP_SUMMARY`
  as a table, each shown literally, the rest counted.
- It exits 1 where a route stopped in what it printed or withheld.
