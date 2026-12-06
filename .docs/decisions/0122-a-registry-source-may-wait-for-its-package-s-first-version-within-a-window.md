# ADR-0122: A registry source may wait for its package's first version, within a window

**Status:** Accepted
**Date:** 2026-12-05

## Context

A registry source naming one `package` (ADR-0003) fails its poll on any
answer that is not the package's versions. A package that is configured
before its first release is published answers 404 at npm, Packagist,
crates.io and Docker Hub, so `herald poll` stops on that source and exits
red at every run until the release. An operator either leaves the package
out of the config until it is published, and must remember to add it, or
reads it through a namespace listing that lists nothing yet (ADR-0039).
A package whose versions herald has seen and that then answers 404 is a
different case: it was removed or renamed, and the operator needs the red.

## Decision

1. **`unpublished = "fail" | "wait"`**, `fail` where absent, on a registry
   source naming one `package`. A namespace source refuses it, as a
   listing holds only published packages.
2. **A waiting source finds nothing while the package is missing.** A poll
   answered 404, whose cursor has seen no version of the package, finds
   nothing and marks the cursor with when a poll first found the package
   missing. The cursor then exists, so the first poll that reads versions
   announces each version it finds, as any later poll does (ADR-0003),
   and drops the mark.
3. **The wait is bounded.** `unpublished_window` ("30d" where absent, at
   most "365d", only beside `wait`) runs from the mark; a poll past it
   that still finds the package missing fails, naming the window, so a
   package that never comes turns red. It fails as a poll refused with
   404 does, which fails the run at once
   ([ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)
   decision 4), as does a 404 for a package seen before.
4. **A package seen before fails on 404 either way.** The wait is for a
   first version only; a cursor that has seen a version fails as before.
5. **Each run says what it holds.** A poll that finds the package missing
   says the source waits and until when, at the info level. `herald
   doctor --online` reads each package's versions once: a missing package
   of a waiting source is a note naming the window, and of any other
   source a gap naming `package` and `unpublished = "wait"`.
6. **An `oci` source naming one `repository` waits the same way**
   (ADR-0042), with the same two keys, where the registry answers its
   first page of tags 404, as a registry with no such repository does; a
   catalog source refuses them, as a catalog lists only pushed
   repositories. Its doctor check names a missing repository as a note
   where it waits and a gap naming `repository` where it does not.
   ghcr.io answers an anonymous pull of an image it has none of as it
   does a private one, with its token service's 403 `DENIED`, which is
   no 404, so an `oci` source of ghcr.io with no token fails there as
   before.

## Alternatives

| Option | Why not |
|--------|---------|
| **Read every 404 on a named package as nothing yet** | A package removed or renamed would go quiet instead of red. |
| **Doctor alone names the 404** | The poll stays red until the operator removes the package, and must be told to add it back. |
| **Wait with no window** | A misspelled package would wait for ever without a word. |

## Consequences

| Threat | What holds |
|--------|------------|
| A misspelled package that never publishes | The window ends the wait and the poll fails, naming the window; doctor names the missing package as a note at once |
| A package removed after its first versions | The cursor has seen versions, so the poll fails as before |
| The first release announced all at once | Each version the first reading finds is announced, bounded by the source's page, as any poll past the first does |

## Related

- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): doctor, whose online check this adds a source's notes to
- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): a registry source and its cursor
- [ADR-0039](0039-a-registry-source-takes-every-package-of-a-namespace.md): a namespace source, which refuses `unpublished`
- [ADR-0042](0042-an-oci-source-announces-an-image-s-tags-on-any-registry.md): an `oci` source, which waits for its repository's first tag, and a source's own check of what it reaches
