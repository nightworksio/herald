# ADR-0156: A branch keeps herald's records in Lunarlight's branch store, and herald rewrites what an earlier herald kept there

**Status:** Accepted; carries out [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) decision 5; supersedes [ADR-0103](0103-a-gitlab-project-keeps-herald-s-records-on-a-branch-as-numbered-versions-each-written-by-one-commit.md) decision 2; amends [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md), [ADR-0026](0026-a-store-s-write-attempts-lock-and-tombstone-are-settings.md), [ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md) and ADR-0103 on what the three stores ask, bound and say; decision 5 amended for a record of a long name by [ADR-0159](0159-a-record-s-long-name-is-its-digest-and-a-record-kept-under-the-name-itself-is-still-found.md)
**Date:** 2026-12-28

## Context

The `git-branch`, `gitlab-branch` and `forgejo-branch` stores keep herald's
records on a branch of a repository. Each held a client of its own for its
forge, with its own compare-and-set: a blob named by its sha on GitHub and
Forgejo, and numbered versions of a record on GitLab.

`lunarlight-store-forge` holds one store for the three forges, `BranchKv`,
over the forge client of
[ADR-0149](0149-herald-asks-a-forge-s-rest-api-through-lunarlight-s-forge-client-in-herald-s-own-words.md).
Read at Lunarlight `2b5657097`:

- A value is the file `value` in a directory of each part of its key, each
  directory's name starting with `_` and every byte but a lower-case letter,
  a digit, `-` and `_` escaped. Its first line is a stamp drawn for that
  write alone, and a write compares the stamp it read.
- GitLab compares a file's `last_commit_id` apart from the commit it makes,
  so there each value has a mark beside it, a file named for its stamp,
  which each write deletes and makes in its one commit.
- `moving` takes a value and the files an application kept it in, and makes
  the one and removes the others in one commit, each old file compared with
  the revision it was read at. What it is stopped at stands, and run again
  it finishes.
- A file at a value's path that holds no stamp, or is longer than is read,
  is told apart, as foreign, and keeps no other value from being listed.

No path herald kept a record at starts with `_`, so the two layouts stand
beside each other and are told apart by name.

## Decision

1. **The three stores are one.** `herald-records` holds it: a `Branch`, a
   repository's branch on any of the three forges, and `BranchRecords`, the
   records on it over `BranchKv`. A store's crate reads its options, says
   what it asks of its forge, and names the repository, the API and the
   token. A record is sealed over the path herald names it by
   (ADR-0005), which is the path it had.
2. **herald rewrites the branch as the store opens, before it reads a
   record.** Every opening that keeps records does, of a command that only
   reads as of one that writes, `herald doctor` among them. It lists the
   root of the branch; where nothing there has the name of an old record or
   of a directory of them, the store is open, and nothing else is asked.
   Otherwise the old records are read at one commit, 100 at a time, and
   moved in commits of up to 100 files.
3. **A store that is not rewritten whole does not open**, and says where
   the rewrite stopped and what mends it. What was moved stands, and the
   next opening goes on from there. A rewrite another run's write raced, or
   an answer that did not come, is tried as often as `[store] attempts`
   says.
4. **The record the store holds stands.** Where an old file is there beside
   a record of the store, as where an older herald wrote after the rewrite,
   the store's record is kept and the old file goes.
5. **A file that is no sealed record is left as it is.** It has the name of
   a record and holds a JSON object of `record` and `seal` alone, or it is
   not herald's. A record sealed with another key is moved byte for byte.
6. **Half a record on GitLab refuses the store**: a `born` file with no
   version, or a sealed version with no `born`. The refusal names its path.
7. **An older herald finds the branch empty.** No mark is left for it: the
   `## Migration` section of the change says to upgrade every herald on a
   branch together, to run one first, and how to go back.

## Differences

| What | Before | Now |
|------|--------|-----|
| The layout of the branch | one file a record, and on GitLab a directory of `born` and one numbered version | `_ledger/_<key>%2Ejson/value`, a stamp on its first line, and on GitLab a mark beside it |
| The first start on a branch an earlier herald kept | nothing | the branch is rewritten, a commit for each 50 records, and on GitLab each 25 |
| A rewrite that cannot finish, for a token that only reads, a rate limit or a race | — | the store does not open and says why; the next start goes on |
| A command that only reads, such as `herald status` or `herald doctor` | opened the store and wrote nothing | rewrites the branch too |
| Opening the store | asked the forge nothing, so an unreachable forge failed the first record read | one request at each start; where the forge does not answer herald does not start, and a server's `/healthz` does not answer |
| An older herald on the branch, or going back to one | read what the newer wrote | finds the store empty and announces again; the branch is reset to the commit before the rewrite to go back |
| On GitHub, a second herald that starts while GitHub still answers the branch as it was before a write | could miss one record another run just wrote | right after the rewrite could miss any of them |
| What a refusal says | the forge's status | Lunarlight's words, the status and what the forge said |
| An empty GitLab project and a fine-grained token | the first write made the branch with Commit: Create, Branch: Read and Repository: Read | asks Project: Read as well, or a branch made by hand |
| An empty GitLab project or Forgejo repository | the first commit was the record | the first commit is a `README.md`, and the record the second |
| Two runs writing a GitLab branch at once | one was refused with 400 until its next run | it is tried again in the same run, up to five times |
| `[store] attempts` | bounded every try of a write | bounds herald's; each may hold up to five of `BranchKv`'s where the branch moved on |
| The most records of a kind listed | 10,000 on GitLab, 100,000 on Forgejo, and what GitHub answers of one directory | 100,000 on GitLab and Forgejo, and GitHub's as it was; the rewrite reads the whole branch, and a branch longer than is read does not open |
| A page of a Forgejo listing | 1000 records | 100 |
| A GitLab record | read with two requests and written with one more | read with one, and written with two more |
| A record longer than could be read back, some 6 MB | written, and then read as corrupt | refused before it is written |
| A file that is not herald's at a record's path, where a whole directory of records is removed | removed unread | reads as corrupt, and the removal stops at it |
| An unsealed file below an old directory | named by `herald housekeep` | left, and not named |
| Half a record on GitLab | read as corrupt and passed over | the store does not open, and names it |
| A `repository` that names none, a token no header carries, or a branch name git does not take | failed at the first request | refused before anything is asked |
| The message of a write's commit | `herald: <path>` | the same; the rewrite's commits say `herald: the records rewritten` |
| A store's read that the forge answers with an error | `GitHub answered 500` | `the forge answered with a status that is no answer to what was asked (500)`, the forge's client's words |
| `herald.toml`, the kinds of store, their options and secrets | — | the same |

## Alternatives

- **Read both layouts.** Every read, listing and compare-and-set would ask
  for two paths, for as long as one branch held one old record.
- **A command that rewrites the branch.** herald on an old branch would read
  it as empty until someone ran it, and announce again.
- **Move a file by its name alone.** `branch` may name a branch with other
  files, whose `notes/` or `rules/` are not herald's.
- **A mark older heralds refuse.** None of them looks for one.

## Consequences

- A forge's requests, paging, conflicts and late answers are Lunarlight's,
  tested there on the three forges; herald tests what it asks of them.
- A rewrite of 1,000 records takes some 80 requests on GitHub, 1,100 on
  Forgejo and over 1,200 on GitLab, whose Free plan takes 100 API requests a
  minute, so a large branch there may take several starts.
- Where `branch` holds files that are not herald's below a directory named
  as one of its own, each opening reads those named `.json` again.
- A GitHub repository that holds no commit does not open the store, where
  its first write failed before.
