# ADR-0114: Preview checks an app's event as the HTTP API does and renders it on each of the app's routes that takes it

**Status:** Accepted; extends [ADR-0095](0095-preview-renders-every-kind-as-its-destination-sends-it-reading-nothing-and-a-gallery-is-generated-from-it.md)
**Date:** 2026-12-05

## Context

[ADR-0095](0095-preview-renders-every-kind-as-its-destination-sends-it-reading-nothing-and-a-gallery-is-generated-from-it.md)
lets `herald preview --event` render a forge's event file as the config's
sources read it. An app's event, herald's event JSON
([ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md)),
could be checked only by sending it: `herald announce --event` reads the
store and posts, and the HTTP API needs a running herald. An app sending
kinds the config declares ([ADR-0018](0018-a-kind-is-data-and-an-event-carries-its-kind-s-attributes.md))
had its events checked by reading its code.

## Decision

1. **`--app <name>` reads the event file as the app's event.** `herald
   preview --event <file> --app <name>` reads the file, or standard input
   for `-`, as herald's event JSON, in place of a forge's delivery;
   `--from` and `--event-name` are refused beside it.
2. **It is checked as the HTTP API checks it**, through the same code as
   `herald announce --event`: the app is in the config, the event's kind
   is one the config knows and its attributes fit it, the app may announce
   its project, and one of the routes the app may announce to takes it
   ([ADR-0121](0121-an-app-s-event-no-route-takes-is-answered-422-each-route-standing-passed-and-doctor-names-a-declared-kind-no-route-takes.md)).
   A check that fails is said as `herald announce --event` says it, and
   preview exits 2.
3. **Each of the app's routes that takes it renders it**, and no other
   route naming the app; `--route`, `--group`, `--format` and `--private`
   narrow and print it as they do a forge's event.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **`herald doctor --event`** | Doctor checks a config; the event and how each route shows it are what preview renders. |
| **Rendering on every route naming the app** | `[apps.<name>] routes` narrows where the app announces, so preview would show posts no delivery makes. |

## Consequences

**An app's events are checked offline** against the config they will be
sent to, each declared kind's attributes and every route that would post
it, with no store, secret or network.

## Related

- [ADR-0015](0015-an-app-is-a-source-routes-name-announcing-with-hashed-tokens-scoped-to-its-projects.md): an app's event and its routes
- [ADR-0095](0095-preview-renders-every-kind-as-its-destination-sends-it-reading-nothing-and-a-gallery-is-generated-from-it.md): preview
- [ADR-0121](0121-an-app-s-event-no-route-takes-is-answered-422-each-route-standing-passed-and-doctor-names-a-declared-kind-no-route-takes.md): an event no route takes
