# ADR-0129: A source may wait for the repository or package it names

**Status:** Accepted; extends [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md) decision 4, whose failed polls leave out a poll of a source that waits for what it names
**Date:** 2026-12-06

## Context

A `gitlab` source named a project its owner had not created yet. GitLab
answered each poll of it with 404, and under
[ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md)
each such poll is a failed poll: a warning until `[run] failing_polls`
polls in a row failed, then a red run on every poll until the project
exists. The config is right; the project is not there yet. A source that
names a package before its first publish meets the same.

GitHub and GitLab answer a private repository a token may not read with
404 as well, so a 404 alone does not tell a repository not yet created
from one the token does not reach.

## Decision

1. **`missing` says what a poll makes of what its source names answered
   as not found**: "fail", where absent, a failed poll as before; or
   "wait", nothing yet. A `github`, `gitlab` and `forgejo` source naming a
   `repository` takes it, and a `packagist`, `crates-io`, `npm` and
   `docker-hub` source naming a `package`.
2. **Under "wait", a poll whose repository, project or package is
   answered with 404 reads nothing yet.** It is no failed poll: its
   cursor stays as it was, it counts no failure and clears its source's
   count, and it fails no run. A forge poll reads it from the
   repository's own answer: where a listing it reads first fails, such as
   a milestone listing, it asks the repository once more and reads the
   failure as nothing yet only where that is answered with 404. A 404 for
   anything else, such as a release or a tag of a repository that exists,
   fails the poll either way.
3. **The poll's line says so**, at the info level: `<source>: GitLab's
   project was not found. The next poll reads it again, as missing =
   "wait" says.`
4. **`herald doctor --online` names it.** It reads the repository or
   package of each source that waits once, and where it is answered with
   404 notes `The source <name>: GitLab's project was not found; each poll
   reads it again until it is found, as missing = "wait" says.` A source
   that does not wait is not read for it.
5. **An owner source and a namespace source take no `missing`**: the
   config refuses it there. An owner's members are what its listing
   finds, so a repository not yet created is no member and fails no
   poll, and doctor names a member file's names its owner does not hold.
   A `ghcr` source takes none either: it polls the images its owner's
   package listing names, so an image not pushed yet is no image of it
   and fails no poll. Nor does an `oci` source.

## Alternatives

| Option | Why not |
|--------|---------|
| **`failing_polls` per source** | A high limit for a source hides its other failures too, such as a token revoked. |
| **Doctor refuses a schedule on a source not found** | herald does not start the schedule, and the run would still fail on each poll until the project exists. |
| **Nothing in herald: create the project first** | A package source cannot be created before its first publish, and the config already says what its operator means. |
| **Every 404 a poll meets is nothing yet** | A tag deleted between its listing and its read, or a release gone, is a failure of that poll; only the source's own repository, project or package says it is not there yet. |
| **A boolean key** | `missing = "wait"` says what the poll does; `true` would say only that something is allowed. |
| **An owner waits for a missing owner or group** | An owner's listing answered with 404 as an organization's or group's is asked again as a user's, and a `ghcr` source's packages likewise, so one 404 does not say the owner is missing. |

## Consequences

| Threat | What holds |
|--------|------------|
| A repository that was deleted, or a token that lost its access, hidden as nothing yet | Only a source that says `wait` reads a 404 so; its line names the repository as not found on each poll, and doctor names it |
| A real failure of a repository that exists read as nothing yet | Nothing yet needs a 404 for the repository, project or package itself; any other failure is a failed poll |
| A request spent each poll on a source that waits | The repository is asked once more only where a poll of a source that waits failed on something other than the repository's own answer; a source that does not wait asks nothing more |

## Related

- [ADR-0003](0003-every-source-becomes-one-neutral-event.md): a source's first poll, which a source that waits has once what it names exists
- [ADR-0029](0029-an-owner-source-polls-each-repository-it-takes-on-its-own.md): an owner's members
- [ADR-0002](0002-three-layers-of-support-and-a-doctor-that-names-the-gaps.md): the doctor
- [ADR-0125](0125-a-read-that-may-pass-is-sent-again-in-the-run-and-a-source-fails-the-run-only-after-its-polls-fail-in-a-row.md): failed polls in a row, extended here
