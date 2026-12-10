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
   - `"page"`, where absent: herald's own page, telling the newest 10
     entries.
   - `{ entries = N }`: the page telling the newest `N`, from 0, its links
     alone, to 80, a feed's longest page; more does not load.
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
3. **The page tells what the instance announced, as its feeds serve it.**
   Where the host is `[federation] domain`, it reads each feed the discovery
   document lists as that feed's own page does, one read of the store a
   feed, and tells the newest entries across them, newest first, each event
   once: its title, linked to its release where it names one and else to its
   first link, each a web address; its project, its day and its feed; and
   its notes, newest open and the rest folded, in `<details>`, which needs no
   script. It tells only an envelope of an event whose `visibility` is
   `public`, never a tombstone, an event not public, or a feed the
   discovery document does not list; a feed the store cannot read tells
   nothing and the page still answers. The notes are the event's Markdown
   body, written by herald's own converter: raw HTML shown as text, a link
   kept only to the web or mail and showing its address, and an image linked
   rather than shown, so the page loads nothing more. It links every
   announcement, in each feed's archive.
4. **Each feed has an archive at `/releases/<name>` under the base**, and
   `/releases` is the first feed's, served wherever the page is and on the
   instance's domain alone. A page of it reads the feed as
   `/v1/feeds/<name>?before=` reads it, the feed's own page size at a time,
   and tells its entries as the page does, public events alone; its link to
   older entries carries the same `before`. It names every feed the
   discovery document lists, and links the page and the feed's JSON. Any
   other name, cursor or host is answered 404; another method, 405.
5. **The page is one self-contained document.** Its style is inline, allowed
   by its SHA-256 in the page's `Content-Security-Policy`:
   `default-src 'none'; style-src 'sha256-…'; font-src data:; img-src 'self';
   frame-ancestors 'none'; base-uri 'none'; form-action 'none'`, with the
   status page's other headers
   ([ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md)).
   It runs no script and asks no other host for anything. It is light or
   dark as the reader's system asks, night where it asks nothing.
6. **The page takes herald.build's design from the theme's source.** Its
   colours are the broadsheet theme's `NIGHT` and `MORNING` tokens
   (`src/index.ts`); its body face is the theme's `fontBody` stack at
   1.125rem and leading 1.6; its headings are the pixel base's Crier face,
   uppercase, at the theme's sizes on its `--t` grid (`src/theme.css`), Crier
   cut to printable ASCII and `·` and carried in the style as WOFF2 data, its
   cut for plain screens beside it as the pixel base has it (`src/base.css`);
   links, focus, the folio's double rule, the rules between sections and the
   imprint's footer are the theme's.
7. **herald's mark and its crab are served under the base** on every host,
   whatever `root` says, and before a host that composes herald per request
   opens a store, each kept a day. The mark, `/mark.png`, is the crab
   and its trumpet on its night sky, 256 pixels square, 813 bytes: the page's
   icon. The crab, `/crab.png`, is the same crab cut out, drawn from
   the rows of the broadsheet theme's `crab` drawing (`src/art.ts`), the one
   herald.build's masthead stands on its wall, at one pixel a cell with the
   rest transparent, 49 by 43 pixels and 613 bytes: the page shows it at three
   screen pixels a cell, drawn pixelated, as the masthead's scene is.
8. **herald's ActivityPub actors carry the mark as their avatar.** Each
   actor's document names `icon`, an `Image` of `mediaType` `image/png` at
   `https://<domain><base>/mark.png`, which the host serving the
   actor serves.
9. **`herald doctor` names what `/` answers** on each layer with an endpoint,
   as a note, and, where `[server] base` is set and herald serves an
   instance or an actor, that the `/.well-known/` documents lie under the
   base, for the site serving the host's root to forward
   `/.well-known/herald`, `/.well-known/webfinger` and
   `/.well-known/nodeinfo` to them.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **The page from the Host header alone** | A request names any host it likes; the page would echo it, and a shared cache could keep the echo. |
| **The page on every host listing the instance's domain** | The discovery document is served on the domain alone, so another host's page would tie an address to the instance that the address does not itself publish. |
| **Listing each project's own actor** | A project's actor is named from a source's or a member's project, which may be private; WebFinger finds such an actor by name, and listing them would enumerate them. |
| **Entries read from the ledger or the activity record** | Both hold private events; the feed holds only what herald publishes, already chosen and withdrawn as public. |
| **A redirect answered 301 or 308** | A browser keeps a permanent redirect, so an operator who changes `root` would not be followed. |
| **The mark inline as a data URI** | Another place, such as an actor's icon, could not name it by URL; served at a path it is cached once. |
| **The square mark at the head of the page** | herald.build shows the crab cut out on its paper; the mark's own night sky is a dark tile on the morning edition. |
| **The crab drawn as SVG or as the CSS of the page** | An SVG of its 49 by 43 cells, one path a colour and a rectangle a run, takes 7,284 bytes against the PNG's 613; inline it would also need `img-src data:`. |
| **Herald.build's own font files linked** | The page would ask another host for them; the subset inline costs 4 KiB of the page. |

## Consequences

- Every host's binary carries the page's style, 7.9 KB with both cuts of
  Crier, the mark, 813 bytes, and the crab, 613 bytes.
- A fediverse server shows each actor with herald's mark, read from the
  actor's own domain; an actor whose domain does not reach herald shows none.
- An operator who wants `/` to say nothing writes `root = "none"`; one whose
  domain has its own site writes `root = { redirect = "https://…" }`.
- The Helm chart takes `server.root` as `"page"`, `"none"` or a map
  `{ redirect: … }`, written as `[server.root]`.
- A page on the instance's domain reads the store once for each feed it
  lists, as a request for each feed's page does.
- The page changes with the config: a feed or an actor added is listed on the
  next request.

## Related

- [ADR-0044](0044-an-instance-is-found-by-its-discovery-document-and-federation-holds-its-identity.md): the discovery document the page links
- [ADR-0099](0099-herald-keeps-what-it-did-with-each-event-never-what-the-event-said-and-shows-it-to-the-operator-alone.md): the status page's headers the page shares
