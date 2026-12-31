# ADR-0128: A poll reads a listing back until it reaches what the poll before read

**Status:** Accepted; extends [ADR-0003](0003-every-source-becomes-one-neutral-event.md), whose `page` is one page of a listing a poll reads, [ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md), whose round also keeps each version published since the poll before, and [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md), whose standings record a poll cut short; decision 2's `Link` reading amended in place on 2026-12-06, decisions 1, 2, 3, 4 and 5 on 2026-12-13, and decisions 11, 12 and 13 added on 2026-12-13; decision 13's reading of a new tag on GitHub amended in place on 2026-12-31
**Date:** 2026-12-06

## Context

Under [ADR-0003](0003-every-source-becomes-one-neutral-event.md) a poll
read the newest `page` items of each listing it asks: releases, tags,
runs, check suites, statuses, pipelines, pull requests, issues, alerts
and package versions. Where more than `page` items were made or changed
between two polls, the rest were never read: a busy repository's runs, a
dependency update that opened forty pull requests, a release train that
pushed many image tags. Nothing said so.

[ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)
keeps how each source stood after its last poll, and reserved `cut` for
a poll that stopped before it reached what it had seen.

GitHub's documented limits, read 2026-12-05: 5,000 REST requests an hour
for a user token or an App installation (15,000 on Enterprise Cloud;
installations scale up to 12,500); `GITHUB_TOKEN` 1,000 requests an hour
per repository (15,000 on Enterprise Cloud); secondary limits of 900
points a minute per endpoint, a `GET` costing one, and 100 concurrent
requests. GitHub and GitLab list at most 100 items a page, Forgejo 50.

## Decision

1. **A cursor keeps how far each listing reached**, as `reached`: by the
   listing's name, when the newest item it held at the last poll was
   made or last changed. Runs, check suites, statuses, pipelines, pull
   requests and issues are dated by when they last changed, GitLab's
   vulnerabilities by when they were detected, releases by when they were
   published (GitHub's and Forgejo's `published_at`, or `created_at`
   where a release names none, and GitLab's `released_at`), as GitHub
   dates a release made of an older commit by that commit, and package
   versions and registry versions by when they were made or pushed. A listing read whole replaces its mark; one answered unchanged
   keeps it.
2. **After the first page, a poll reads the next page while the last it
   read holds nothing the poll before had read**: no item made or
   changed before the listing's mark, or, for tags, listed with no time,
   no tag the cursor has seen; GitHub's tags, listed by name, are read
   as decision 13 says. An item made or changed at
   the mark itself may be one the poll before did not read, as a forge
   dates items to the second, so a page holding one is read past; the
   identities the cursor has seen keep an item read twice from being
   announced twice. Each page is weighed by Lunarlight's poll
   `ReadBack`, given the listing's mark and no ids, as Lunarlight's
   forge weighs a listing. An issue listing asks only for the issues
   changed at or after the mark, by `since` on GitHub and Forgejo and
   `updated_after` on GitLab, and is read whole, to its end, up to
   `pages`, as Lunarlight's forge reads one: Gitea lists a repository's
   issues newest opened first whatever `sort` asks, so an issue opened
   long ago and changed since is listed past issues the poll before had
   read. A first poll of Forgejo's issues reads one page and marks the
   listing as read when Forgejo answered, by its `Date`, where that is
   later than the newest change the page lists: an issue changed before
   the poll that the page does not list would otherwise be listed by the
   next poll's `since`, and announced. The next page is the
   one the forge names: in its `Link` header, the target of the first
   link whose `rel` lists `next`, GitLab's GraphQL `pageInfo`,
   crates.io's `meta.next_page` or Docker Hub's `next`. A `Link` header
   is read as RFC 8288 writes links, here and wherever herald pages by
   one, a GitLab store's listing and an OCI registry's among them: links
   are split at the commas outside a target's `<…>` and outside a quoted
   string, a parameter's name and a relation type are read in any case,
   a `rel` is a list of relation types split at spaces, quoted or a bare
   token, and only a link's first `rel` counts. A link not written as
   `<target>` and its parameters is no link, so a header naming `next`
   only in one names no next page. Where a REST forge names no link at
   all and the page is full, the next is asked by its number.
3. **It reads at most `pages` pages of a listing**, 4 where absent, at
   least 1 and at most 16, set as `sources.<name>.pages`. The default
   costs nothing in the steady state, where the first page holds what
   the poll before read. A source polled every 5 minutes, 12 polls an
   hour, whose ten listings all read 4 pages every poll asks 480
   requests an hour, under `GITHUB_TOKEN`'s 1,000 an hour for one
   repository; at 16 pages it asks 1,920, which a user token's or an
   App's 5,000 holds. A poll's pages of one listing are a few points of
   an endpoint's 900 a minute, asked one at a time. Whatever `pages`
   reads, the cursor remembers every identity it may list of items told
   by their identity alone (decision 11).
4. **A listing with no mark reads one page**: a source's first poll, the
   first poll of a signal it takes later
   ([ADR-0127](0127-a-signal-a-source-takes-later-is-first-polled-as-a-new-source-is.md)),
   and a cursor kept before this decision. Tags read back only where the
   cursor keeps the validators of the tag listing, but for GitHub's REST
   listing, read whole (decision 13).
5. **The first page alone is asked conditionally**, with the cursor's
   `ETag` and `Last-Modified`, each kept only where a request can carry
   it back, as Lunarlight's `Validators::of` keeps them; an answer that
   nothing changed ends the poll of the listing, its mark kept. Forgejo's
   issues, once marked, are asked with none, as a first page in the
   order Gitea lists them that did not change says nothing of the pages
   past it.
6. **A next page is asked only under the forge's API**: a `Link` or
   `next` naming another host or path is not followed.
7. **What every page lists is read as the first page is**, each item
   once where it moved from one page to the next while they were read.
   Package versions, image tags and registry versions announce the newest
   `page` of them and each published at or after the mark; npm and Packagist
   answer every version at once and announce so too. The Forgejo
   listing of an owner's packages, read until a repository has a page of
   versions, also reads on until one before the mark, up to
   `pages` past the page that filled it.
8. **A poll that stops at `pages`, or at a next page it does not ask,
   before a page held what the poll before had read, is cut.** It does
   not fail the poll or the run: its standings record when, as `cut`;
   the poll's log line warns; `herald status` prints the source; and
   `herald doctor` notes it, read from the standings.
9. **A member an owner polls through GraphQL is read back on its own**:
   its releases and tags come in one batched request, which reads no
   next page. Where the full page of either holds none its cursor has
   seen, and its cursor names the signal as polled, that round polls the
   member again on its own through REST, as a repository source is
   polled, its listings read back under `pages`; only what that poll
   reads is announced for it, and it is cut only where that poll is.
10. **Listings read whole are left as they were**: an owner's members
    and packages, GitLab's image tags and an OCI registry's tags, each
    bounded by `most_packages` or their own limits.

11. **What a poll announced before is told by an item's time where its
    forge fixes it, and by its identity where it does not.**
    - **A fixed time.** A GitHub or Forgejo release's publication, a
      pull request's, an issue's or an alert's time its identity names,
      a package or registry version's publication other than an image
      tag's, and a feed entry's own date never change. The cursor keeps,
      as `signals_began` by signal and `began` for a source whose events
      carry none, the newest such time the first poll that found the
      signal read. A later poll never announces an item of a fixed time
      older than that, nor one older than `[store] keep_ledger` (90
      days) before the round, past which the ledger may have forgotten
      its claim. So an item the cursor forgot, or a route added later,
      is never offered one the source had before.
    - **By identity alone.** Tags, image tags on ghcr.io, GitLab, Docker
      Hub and OCI registries, feed entries with no date, runs, check
      suites and statuses, deployments, milestones and GitLab's
      releases, whose `released_at` their author sets, are told apart by
      the identities the cursor has seen. The cursor keeps them seen
      ahead of every other: those a poll found, read past, left unread
      or listed already seen, then the items of a fixed time, then what
      it saw before. Its `remembered` defaults to the larger of 500 and
      every identity one poll may list of them: `pages` times `page` for
      each listing read back (GitLab's releases, tags, deployments, and
      each listing of runs), `most_packages` where it may list image
      tags through the forge's API, `most_tags` for each image it reads
      through the registry (10000, at most 100000, as an OCI source's),
      and `milestones.most`; and a `remembered` the source names
      may not be less. A store with no cursor (`markers`) keeps such a
      source as before, as each of its polls is a first.
    - **The ledger keeps what is still listed.** A run that finds the
      ledger entry of an item told by identity alone already announced
      marks it `found` where its claim and its last find are older than
      half of `keep_ledger`, one write each half at most, and an entry
      expires only `keep_ledger` after the later of the two
      ([ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md)).
12. **A store whose records are smaller than such a cursor fits it**, as
    [ADR-0042](0042-an-oci-source-announces-an-image-s-tags-on-any-registry.md)
    fits an OCI source's: an identity is sized at the API's address, a
    20-digit id and a 128-character name, or an image's registry, a
    255-character name and a 128-character tag. Where the source names
    neither `remembered` nor the bound in the way, the store lowers
    `pages` to 1, then `most_packages` or `most_tags`, then `page`, and
    sets
    `remembered` to the most that fits beside what a poll lists, and
    `herald doctor` names the value. A `remembered` the source names, or
    a `page`, `pages`, `most_packages` or `most_tags` whose identities
    cannot fit, is refused at load.

13. **Tags are read in date order where the forge lists them so, and
    whole where it does not.**
    - **GitLab** lists a repository's tags by `order_by=updated&sort=desc`
      and **Forgejo** newest first: Forgejo's `GetTagInfos` lists them by
      `for-each-ref --sort -*creatordate` and sorts them by their tagger's
      time, newest first, as Gitea's `repo_tag.go` does. Each is read back
      to a page holding a tag the cursor has seen, its first page asked
      with the cursor's validators.
    - **GitHub with a token** lists them through its GraphQL API, `refs`
      under `refs/tags/` ordered by `TAG_COMMIT_DATE`, newest first, at
      most 100 a page (GitHub's bound on `first`), each next page by its
      `endCursor`, read back to a page holding a tag the cursor has seen,
      which names each tag's message and time. A GraphQL listing
      has no validators, so each poll asks its first page and then the
      repository's own answer: two requests a poll, and one more each page
      read back, a GraphQL page costing one of a user token's or an App's
      5,000 points an hour. `TAG_COMMIT_DATE` orders a tag by the
      commit it tags, so a new tag of an old commit is listed past newer
      ones, and found only where the read reaches it.
    - **GitHub without a token** lists them by name through REST, which a
      poll cannot stop by, so the listing is read whole: every page up to
      `pages`, a first poll's too, its first page asked with no
      validators, as Lunarlight's `ReadBack::whole` reads one, and cut
      where `pages` stops it before the end. Each poll asks the listing
      and the repository's own answer, with no `304` to spare them: two
      requests a poll for a repository of at most `page` tags, and one more
      each page past it up to `pages`, against GitHub's 60 unauthenticated
      requests an hour for an address.

## Alternatives

| Option | Why not |
|--------|---------|
| **Stop at an identity the cursor has seen** | A run, check suite or status a source filters out by `runs.*` is never seen, so a page of them would read as unreached; and an item's identity does not say it changed since. |
| **Read every page every poll** | A listing of thousands of closed issues or old runs costs as many requests each poll, which `GITHUB_TOKEN`'s 1,000 an hour does not hold. |
| **Ask the forge for items changed since a time** | GitHub filters runs by when they were created, not changed, and its check suites and releases by no time; GitLab's and Forgejo's filters differ by listing. |
| **Fail the poll where it stops short** | What it read is sound and announced; a failure would hold the cursor back and read the same pages again. |
| **No ceiling, read until reached** | A cursor left untouched for weeks would page through a whole history in one run. |
| **GitHub's REST tags read back by name** | A tag named below every seen one, such as `v10` past `v9` or `v1.0.0` past `v0.9`, is listed past a page of seen tags, and never read. |
| **The ledger alone tells what was announced** | An item a poll records without announcing it, as a first poll does past `backfill`, has no claim; a claim expires after `keep_ledger`; and a route added later holds none. |
| **A larger fixed `remembered`** | No fixed number holds every tag a listing may name, and one large enough for the largest costs every small cursor its bytes. |

## Consequences

- A burst of up to `pages` × `page` items a listing between two polls is
  announced, 120 at the defaults, where 30 were before.
- A poll that read back asks more requests: up to `pages` a listing,
  only while each page is full of what is new.
- A poll cut short says so in the log, in `herald status` and in
  `herald doctor`, with the setting to raise.
- The cursor holds one time for each listing it reads, and one for each
  signal it began to tell by time, a few bytes.
- A cursor of a source listing many tags or image tags is larger: at
  `most_packages` of 1,000 an image-listing source remembers 1,000 or
  more. On `repo-variables`, `deno-kv` and `dynamodb` its `pages` and
  `most_packages` are lowered to fit, so a listing of more images than
  that is refused for the round until a store that keeps more is given.
- An entry of an item still listed is written once each half of
  `keep_ledger`, and kept while the item is.
- A GraphQL owner's member whose burst passes a page costs that round
  the requests of its own REST poll, and is read back as a repository
  source is.

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): what a poll reads, `page` extended here
- [ADR-0035](0035-a-source-announces-the-versions-of-its-repositories-packages.md): the package versions a round keeps
- [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md): how each source stood after its last poll, `cut` recorded here
- [ADR-0127](0127-a-signal-a-source-takes-later-is-first-polled-as-a-new-source-is.md): the first poll of a signal taken later reads one page
