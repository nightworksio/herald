# ADR-0103: A GitLab project keeps herald's records on a branch, as numbered versions each written by one commit

**Status:** Accepted; how a branch holds herald's records amended by [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) on 2026-12-14; decision 2 superseded, and decisions 1, 3, 4 and 5 amended, by [ADR-0156](0156-a-branch-keeps-herald-s-records-in-lunarlight-s-branch-store-and-herald-rewrites-what-an-earlier-herald-kept-there.md): the layout, what a refusal says, the first commit, the bounds and the token
**Date:** 2026-11-28

## Context

The `git-branch` and `forgejo-branch` stores
([ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md),
[ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md))
keep one file per record and replace it only as it was read, because their
forge's API refuses a write naming a blob that is no longer the file's.
GitLab's files and commits APIs check a `last_commit_id` apart from the
commit they make, so a file rewritten in place may replace a change landed
between the check and the commit.

GitLab's commits API (`POST /projects/:id/repository/commits`) makes one
commit of several actions. Gitaly applies them to the tree of the branch's
head: a `create` of a file that exists and a `delete` of one that does not
are refused, and the branch is moved only from the head the commit was
made on. A commit whose actions name the files a record holds is therefore
a compare-and-set of that record.

## Decision

1. **The `gitlab-branch` store keeps the records on a branch of a GitLab
   project.** `herald-state` (`branch`), sealed with the store's `key` as
   every store kept where others can write is (ADR-0005). `repository` is
   the project's path, the run's own `CI_PROJECT_PATH` where absent; `api`
   is the REST API's base URL, the run's own `CI_API_V4_URL` where the
   store names no repository and GitLab.com's where it names one, so
   GitLab Self-Managed and GitLab Dedicated are reached by `api` or by a
   run in their own CI/CD. `token` names a secret and has no default: a
   CI/CD job token cannot create commits through the API. It is sent as
   GitLab takes an access token (`Authorization: Bearer`), only to `api`,
   held by the run's scrubber; a refusal is shown by its status alone.
2. **A record is a directory of numbered versions.** The record at `p` is
   the directory `p/` holding `born` and one file named for its version,
   `1` first. A read lists `p/` at the branch's head through the
   repository tree API and reads the newest version's blob by its id; a
   directory holding `born` and no version, or versions and no `born`,
   reads as corrupt. Each write is one commit:
   - a new record creates `p/born` and `p/1`;
   - a write over version `n` creates `p/n+1` and deletes `p/n`;
   - a removal deletes `p/n` and `p/born`.
   GitLab refuses a commit whose files moved since herald read them with
   `400`; herald then lists `p/` again, and takes the refusal as the
   record changed where `born` is there (a new record), `p/n` is gone (a
   write) or `born` is there and `p/n` is gone (a removal); a removal that
   finds `born` gone has nothing left to remove. Any other `400`, such as a
   commit refused because the branch moved since GitLab read its head, is
   shown as the store's refusal: nothing is written, and the next run
   writes again, so a run writes one record at a time.
3. **A branch is made once**, as ADR-0090 decision 3 makes Forgejo's:
   herald's first write makes `herald-state` in an empty project; in one
   that holds other branches it is made once with no history, and until
   then a write says so with the git commands. GitLab's commits API starts
   a new branch from `start_branch` or `start_sha` alone, so herald cannot
   make it with no history itself.
4. **Reads are bounded.** A directory is listed 100 entries a request, the
   most GitLab's REST API answers a page, by keyset pagination (GitLab
   17.1 and later), going on only with the `page_token` its `link` header
   names, sent to `api` alone; at most 10000 entries, as many as
   GitLab.com's Free plan lists within its burst of 100 API requests a
   minute; a directory past that is refused. A record is at most 1 MB, as
   git-branch's are, well within the 20 MB past which GitLab takes 3
   commits each 30 seconds.
5. **The token the store needs.** A fine-grained personal access token
   whose project resources take Commit: Create (`POST
   /projects/:id/repository/commits`), Branch: Read and Repository: Read
   (the tree and blob reads), or a project access token with the `api`
   scope and a role that may push to the branch. The settings reference
   and `.docs/first-run.md` say that the `api` scope reaches every API
   call the role may make.
6. **`herald init` picks it on GitLab** for a way in that cannot read its
   posts back, as it picks `forgejo-branch` on Forgejo
   ([ADR-0091](0091-herald-init-writes-a-first-config-and-its-workflow-and-posts-one-test-message.md)
   decision 4), naming the token's secret `HERALD_STORE_TOKEN` or as
   `--store-token` gives it.

## Alternatives considered

| Option | Why it lost |
|--------|-------------|
| **One file per record checked by `last_commit_id`** | A write between GitLab's check and its commit would be replaced (ADR-0090 decision 5). |
| **A lock file and a lease** | A run that stops holding the lock blocks every write until the lease ends, and every write costs two more commits. |
| **List the branch's whole tree recursively** | Every read of one record would page through every record's files. |
| **Read a record through the files API by path** | Its answer names the file at the branch's head as it stands, not the version the listing found, and its rate limit is per file path. |

## Consequences

- A GitLab project, on GitLab.com, GitLab Self-Managed or GitLab
  Dedicated, keeps herald's records in its repository with no database.
- A read costs two requests and a write one commit, which GitLab.com's
  rate limits count; few records, kept short by retention, suit it.
- Two runs writing the branch at once may see one refused; the refused one
  writes again on its next run.

## Related

- [ADR-0005](0005-an-announcement-is-sent-once-and-finished-if-interrupted.md): the stores and sealed records this extends
- [ADR-0090](0090-a-forgejo-repository-keeps-herald-s-records-on-a-branch-as-a-github-one-does.md): the Forgejo store; its decision 5 superseded here
- [ADR-0091](0091-herald-init-writes-a-first-config-and-its-workflow-and-posts-one-test-message.md): the first run that picks it
