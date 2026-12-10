# ADR-0141: The root of herald's base answers a page linking only what the host serves to anyone, a redirect, or nothing

**Status:** Accepted; extends [ADR-0044](0044-an-instance-is-found-by-its-discovery-document-and-federation-holds-its-identity.md)
**Date:** 2026-12-10

## Context

Every host answered `GET /` under `[server] base` with 404, `herald serves no
such path here`: `herald server`, the container, the Worker and the other wasm
hosts, and the Lambda. A person who opens an instance's address, such as
`https://herald.nightworks.io/`, learns nothing of what answers there, while
`/.well-known/herald` on the same host describes the instance to other
heralds.

What a host serves to anyone is already fixed by other decisions: the
discovery document and the feeds it lists on the instance's domain
([ADR-0044](0044-an-instance-is-found-by-its-discovery-document-and-federation-holds-its-identity.md),
[ADR-0046](0046-a-herald-feed-publishes-each-public-event-as-a-proved-envelope-and-the-api-signs-every-answer.md)),
and each actor WebFinger finds on its domain
([ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md),
[ADR-0036](0036-a-route-announces-each-project-as-an-actor-of-its-own.md)).
The operator's status page is served to the operator alone
([ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)).

herald's public site, `herald.build`, sets herald's look: the broadsheet
theme of the euclid platform, `packages/themes/herald-broadsheet`, standing
on `packages/themes/pixel-base`.

## Decision

1. **`[server] root` says what `/` under the base answers**, on every host,
   through the one router every host answers by:
   - `"page"`, where absent: herald's own page.
   - `"none"`: a 404, as a path herald does not serve, for any method.
   - `{ redirect = "<address>" }`: a `GET` is answered 303 with `Location`
     the address, as WHATWG writes it. The address is HTTPS, or plain HTTP on
     a loopback host, as a destination's base may be
     ([ADR-0007](0007-secrets-stay-out-of-reach-and-every-inbound-request-is-verified-first.md)),
     and names no user; any other does not load, named by `server.root`.

   Under the page and the redirect, a method other than `GET` is answered 405
   with `Allow: GET`.
2. **The page shows only what the host it is asked on serves to anyone.**
   Where the host is `[federation] domain`, it names the domain and links the
   discovery document and each feed that document lists, by the same URLs.
   Where actors are served on the host, it links each actor a route names as
   its one actor, as WebFinger and the actor's document find it there, by its
   handle; an actor named from a project's name is not listed. On any other
   host it names herald alone. It says whether the status page is served
   there, and links nothing of it. It never reads the Host header into the
   page: the domain shown is the config's own, equal to the host asked.
3. **The page is one self-contained document.** Its style is inline, allowed
   by its SHA-256 in the page's `Content-Security-Policy`:
   `default-src 'none'; style-src 'sha256-…'; font-src data:; img-src 'self';
   frame-ancestors 'none'; base-uri 'none'; form-action 'none'`, with the
   status page's other headers
   ([ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)).
   It runs no script and asks no other host for anything. It is light or
   dark as the reader's system asks, night where it asks nothing.
4. **The page takes herald.build's design from the theme's source.** Its
   colours are the broadsheet theme's `NIGHT` and `MORNING` tokens
   (`src/index.ts`); its body face is the theme's `fontBody` stack at
   1.125rem and leading 1.6; its headings are the pixel base's Crier face,
   uppercase, at the theme's sizes on its `--t` grid (`src/theme.css`), Crier
   cut to printable ASCII and `·` and carried in the style as WOFF2 data, its
   cut for plain screens beside it as the pixel base has it (`src/base.css`);
   links, focus, the folio's double rule, the rules between sections and the
   imprint's footer are the theme's.
5. **herald's mark is served at `/herald/mark.png` under the base** on every
   host, whatever `root` says, and before a host that composes herald per
   request opens a store: the crab and its trumpet, 256 pixels square, 813
   bytes, kept a day. The page links it as its icon and shows it.
6. **`herald doctor` names what `/` answers** on each layer with an endpoint,
   as a note.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The page from the Host header alone** | A request names any host it likes; the page would echo it, and a shared cache could keep the echo. |
| **The page on every host listing the instance's domain** | The discovery document is served on the domain alone, so another host's page would tie an address to the instance that the address does not itself publish. |
| **Listing each project's own actor** | A project's actor is named from a source's or a member's project, which may be private; WebFinger finds such an actor by name, and listing them would enumerate them. |
| **A redirect answered 301 or 308** | A browser keeps a permanent redirect, so an operator who changes `root` would not be followed. |
| **The mark inline as a data URI** | Another place, such as an actor's icon, could not name it by URL; served at a path it is cached once. |
| **Herald.build's own font files linked** | The page would ask another host for them; the subset inline costs 4 KiB of the page. |

## Consequences

- Every host's binary carries the page's style, 6.7 KB with both cuts of
  Crier, and the mark, 813 bytes.
- An operator who wants `/` to say nothing writes `root = "none"`; one whose
  domain has its own site writes `root = { redirect = "https://…" }`.
- The Helm chart takes `server.root` as `"page"`, `"none"` or a map
  `{ redirect: … }`, written as `[server.root]`.
- The page changes with the config: a feed or an actor added is listed on the
  next request.

## Related

- [ADR-0044](0044-an-instance-is-found-by-its-discovery-document-and-federation-holds-its-identity.md): the discovery document the page links
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the status page's headers the page shares
