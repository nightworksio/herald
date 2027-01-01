# ADR-0159: A record's long name is its digest, and a record kept under the name itself is still found

**Status:** Accepted; amends [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md) on the path a record is kept at and what reading it asks, and [ADR-0156](0156-a-branch-keeps-herald-s-records-in-lunarlight-s-branch-store-and-herald-rewrites-what-an-earlier-herald-kept-there.md) decision 5 for a record of a long name
**Date:** 2027-01-01

## Context

herald keeps one record per path, and a path holds names nothing bounds: a
forge's API address with a project's full path and a branch, the URL of an
ActivityPub key, which a stranger chooses, a project's, a subscriber's, a
person's or a source's name, a delivery's id, a schedule's thread. Every
byte of a name but a letter, a digit, `.`, `_` and `-` is written as three.

Each store takes a key up to a length of its own, 1024 bytes on
`fastly-kv`, and a record whose key is longer is never kept there. A key of
at most 512 bytes, the bytes of its parts and one for each part, is one that
every store takes, and herald bounds its keys by it. Only a CODEOWNERS file
and a base branch had a digest for a long name
([ADR-0076](0076-a-kept-codeowners-file-s-long-name-is-its-digest.md),
[ADR-0083](0083-a-release-is-held-back-by-a-base-branch-whose-head-failed-a-check-read-once-a-round-on-kept-validators.md)).

A herald of an earlier version may run beside this one while it is deployed.
It knows a record by the written-out name alone: it reads nothing where this
one writes, makes the record anew there, and counts its versions from 1.

## Decision

1. **A name longer than 320 bytes as written in a path is `~~` and its
   SHA-256** in lowercase hex, and one longer than 160 where the path may
   hold others: a directory of a source, an actor, a destination or a project,
   what such a directory holds, and a feed. Each `~` of a written-out name is
   followed by two hex digits, so no written-out name is a digest's. Each
   name of a path is shortened by itself, so a directory is named without
   knowing what it holds, and what stands beside a name in its segment, as a delivery's
   scheme, a schedule's announcement and chore, and an audit's day, stays
   readable. No path holds more than three such names, so with the prefix
   `herald` a key is at most 509 bytes.
2. **A pull request's name is written out whatever its length**: a host, an
   id its forge drew and a number, which are each bounded, and the start it
   shares with its repository's others is what they are found by. A
   CODEOWNERS file and a base branch keep the names they have.
3. **A record of a shortened name is looked for under both names**, the
   written-out one first, so that one another run moves meanwhile is found
   at one of them. It is written under the digest, and then the other one is
   removed. Reading writes nothing. Where a store refuses to read the
   written-out name, as one longer than it takes, it holds nothing under it.
   A record whose name is not shortened is asked for as it was.
4. **Of a record held under both names, the written-out one is the last
   written, unless it is the one the other replaced.** A record written
   under a digest holds the digest of the store's token of the one it
   replaced, so one whose removal failed is told apart from one an earlier
   herald wrote since. The latter's version counts on from the other's, so a
   caller that read the other does not write over it unseen.
5. **A removal removes both**, the written-out one first: where it stops
   between the two, the record is left, and not one it replaced.
6. **A listing shows a record held under both names once**, and lists a
   directory of a shortened name under both of its names.
7. **A seal is over the path a record is kept at.** A record is opened under
   the name it is read at, and sealed anew under the one it is written at.
   The rewrite of a branch (ADR-0156) does the same for a record an earlier
   herald kept under a long name, and leaves it where it is where the
   store's key did not seal it.

## Differences

| What | Before | Now |
|------|--------|-----|
| The path of a record with a name past 320 bytes, or past 160 among others | the name written out | `~~` and the name's SHA-256, from the next write on |
| A name so long that the store reads no such path | failed each time | kept |
| Reading or comparing such a record | one request | two |
| Writing one still under its written-out name | a read and a write | two reads, a write and a removal |
| Removing one | a read and a removal | a read under each name, and a removal of each found |
| Listing a directory of such a name | one listing | two |
| An earlier herald, or going back to one | | does not find such a record once this one has written it, as where its project was never announced or its delivery never came |
| On a branch an earlier herald kept as files, such a record another key sealed | moved byte for byte | left where it is |

## Alternatives

- **Take the record of the higher version.** An earlier herald counts from 1
  again, and a record written whatever its version never counts on, so its
  write would be passed over and then removed.
- **Rewrite every record as the store opens.** It asks every store for a
  listing of everything at each start, and an earlier herald beside it
  writes the old names again.
- **Choose by the length of the whole path.** A directory's name would hang
  on what it holds, and a listing could not name it.
- **One limit for every name.** Three names of a path leave each 160 bytes.
  A run on a GitHub Enterprise Server passes that with names of ordinary
  length, and would be asked for twice and moved for nothing.

## Consequences

- A record of a long name that is never written again stays under its
  written-out name until it expires or is removed.
- What an earlier herald removes stays where this one has written it.
- The two names are two keys, and no store compares them as one. Where a
  record is moved and removed by another run between the read and the write
  of a run that read it under its written-out name, that write makes it anew.
- `repo-variables` has no token but a record's own bytes, so an earlier
  herald's write of the very bytes that were replaced is not seen.
- With a `[store] prefix` of more than 9 bytes, a subscription whose
  destination, project and subscriber each have a name of nearly 160 bytes is
  past the 512.
