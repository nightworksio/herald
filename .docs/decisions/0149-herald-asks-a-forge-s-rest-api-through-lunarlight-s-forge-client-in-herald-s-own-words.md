# ADR-0149: herald asks a forge's REST API through Lunarlight's forge client, in herald's own words

**Status:** Accepted; decision 8 amended in place on 2026-12-28, as Lunarlight reads one tag; decisions 13 to 16 added on 2026-12-31; decisions 17 to 22 added on 2027-01-01; extends [ADR-0146](0146-herald-takes-lunarlight-s-ports-and-components-as-its-own-and-keeps-only-its-product-logic.md) to `lunarlight-forge`; narrows [ADR-0041](0041-an-owner-learns-of-its-repositories-by-push-and-reads-as-a-github-app.md) decision 3's `api`
**Date:** 2026-12-26

## Context

ADR-0146 has herald take Lunarlight's components and keep only its product
logic. `lunarlight-forge` holds the REST APIs of GitHub, GitLab and
Forgejo as requests and answers: where each forge's API is, a GitHub App's
JWT, its installation and its installation tokens.

Read at Lunarlight `ebc0f0bf6`:

- `Api::at` refuses plain `http`, which herald's config takes for a forge
  on a private network; `Api::at_allowing_http` takes it.
- An API's address with an upper-case scheme, a login, a query or a
  fragment is refused by both, as is a host written past ASCII.
- An answer that does not parse is refused without the parser's detail.
- An installation's `account` is read only with a `login`. GitHub answers
  an enterprise's installation with an `account` that has none.

## Decision

1. **Hosts, public APIs and GraphQL endpoints are Lunarlight's.** Which
   forge a web host is, where its API answers, whether an API is a GitHub
   Enterprise Server's, and the GraphQL endpoint beside a REST API are
   `lunarlight-forge`'s and `lunarlight-http`'s. herald's `Forge` stays: it
   carries the config's names and herald's texts.
2. **App tokens are Lunarlight's flows.** The JWT an App asserts itself
   with, the lookup of its installation, the mint, narrowed or whole, and
   the revocation go through `App` and `Api`. Which permissions herald asks
   for, and how it keeps, seals and scrubs a token, stay herald's.
3. **Every request is herald's.** An `Api` is made by
   `Api::at_allowing_http` of the address as WHATWG writes it, says it is
   sent by herald's `User-Agent`, and reads as much as herald parses.
4. **A refusal is said in herald's words.** A status, an answer too long
   and a request nothing answered read as they do for every other source.
   An answer that is not readable JSON is refused as "the forge's answer is
   not the JSON it should be", without the parser's detail. Decided by the
   owner on 2026-12-26.
5. **An `api` no token can be minted at is refused at load.** The `api` of
   a GitHub App, of a forge source, of a `ghcr` source and of a store kept
   on a forge is a web address whose scheme is lowercase and that names no
   user, no query and no fragment; any other is refused as "is not a web
   address". Decided by the owner on 2026-12-26.
   A refusal of any address the config gives quotes it only where it holds
   no `@`, `?` or `#`: beside one of those a password or a token may be
   written, and a refusal is printed in a run's log.
6. **A narrowed token names its repository exactly.** Lunarlight's
   `InstallationToken::within` sets the case of a repository's name aside;
   herald also holds the one repository GitHub's answer names to the name
   it asked for, case and all, and revokes the token where they differ.
7. **The App of an installation named by its id is read by herald.** Where
   the config fixes `installation = <id>`, herald reads the `app_id` of
   GitHub's answer itself, and nothing of its `account`, so an
   enterprise's installation is read as any other. Lunarlight owes reading
   an `account` without a `login`.
8. **Webhooks, files and owner events are read by Lunarlight's flows.** A GitLab project's webhooks and a token's own scopes; the bytes
   of a member file, a CODEOWNERS file and a workflow; and an owner's
   events on GitHub and its activity feed on Forgejo. A listing of webhooks
   cut short is refused, as it does not say whether one points at herald.
   One tag is read by `Repository::tag`, where its forge's listing leaves
   its time or message out, or a webhook names it. A tag's time is its own
   where it is annotated, and else its commit's.
9. **An owner's event is new by herald's own number.** herald keeps the
   newest event's id alone, so an event is new where its id is past that
   one, and a read reaches back at any older event. Lunarlight's own
   judgement compares ids for equality and is not taken.
10. **A rate limit is told by the answer's status and headers**, of either
    family and whichever forge sent it, as `lunarlight-http` reads them.
    GitHub's message of a 403 and its GraphQL answer of 200 are read by
    herald beside them.
11. **An answer that nothing changed is refused where nothing was kept to
    ask with**, as Lunarlight refuses it. It is no file and no event read.
12. **The `repo-variables` store asks for its variables through the same
    client.** The variables' names, what each holds, the lock and its
    abandonment, the token minted for a write and the advice a refusal gives
    stay herald's, and a record is kept as it was, byte for byte.
13. **An owner's members are polled together by Lunarlight's batch, and
    GitHub's tags listed by its poll.** A batch asks every member for what
    any of them takes, and herald tells each member's releases and tags as
    its own signals take them. Which members are asked in full, what is
    new, and what an edit is stay herald's. GitHub's GraphQL listing names
    each tag's message and time, so a tag is read on its own only where the
    listing gives it no time.
14. **A repository and its releases are read by Lunarlight's flows.** One
    release by its tag, the listing by its poll, and the repository itself:
    its name, its page, who may see it, its topics and properties, and its
    owner, whose packages are listed. A GitLab project is announced by its
    name and not its path. Which releases are announced, and that the
    newest time read never goes back once a release is deleted, stay
    herald's.
15. **Packages and images are listed by Lunarlight's flows.** An owner's
    packages and a package's versions on GitHub, and a project's packages,
    images and image tags on GitLab. herald says GitHub lists a package's
    versions newest first, as its documentation's examples do, so a poll
    stops at one it had read. Which packages are announced, a tag that
    moves, the identities and the most entries read stay herald's. An
    owner's packages on Forgejo are listed by herald, which reads on until
    the repository it polls has a page of them. Lunarlight owes a listing
    stopped by its caller.
16. **A delivery of a release, a tag, a package or an owner's repositories is
    read by Lunarlight's `Delivery`**, by its forge's own header. What a
    source takes of it, the repository or owner it has to be of and the event
    it makes stay herald's. Deliveries of pull requests, issues, runs,
    milestones, deployments and alerts are read by herald.
17. **A merge queue's write calls and a job's re-run are Lunarlight's
    flows**: a pull request handed to its forge's queue or taken out of it,
    its branch brought up to date, the pull request merged, and a job run
    again. herald judges what the forge answered: a status of 400 to 499 but
    408 and 429, or a refusal in a success's body, is a refusal, and
    anything else but a success is lost and read back. herald hides the
    write credential in what a refusal says, and a part of it where the text
    is cut within it.
18. **A person is signed in by Lunarlight's OAuth client**: a device's codes,
    the wait for its token, the scopes GitLab says a token holds and its
    revocation. Their role, the job and its run, the pull request approved,
    who approved it and the installations their token reaches are read by
    its forge client. What a token may hold stays herald's. The scopes
    GitHub names in a header, an account's name and a merge request's
    commits are read by herald, as Lunarlight reads none of them.
19. **A merge queue's reads are Lunarlight's flows**: the pull requests into a
    branch and one alone, its label events, comments, reviews, pushes, files
    and commits, the forge's queue or merge train, the repository and its
    branch, what the branch requires, a head's checks, a person's role, who
    else may write the repository, and the failed runs and jobs a re-run is
    planned from. What each says of a pull request stays herald's ruling, by
    the forge's own words and not by Lunarlight's states: which conclusion
    passes, which review approves, which comment is a gesture, who holds a
    role and whose head is on a fork. A listing is read no further than 500
    items in pages, and one cut there is never taken as whole.

    herald reads four things itself. GitHub's role of a person is told by
    what GitHub says they may do, as Lunarlight takes a role's name where
    GitHub says nothing of it. Whether GitHub's rules of a branch were read
    whole is not said by Lunarlight's read of what a branch requires, so
    their listing is read once more for that alone. GitLab's account of a
    username is taken only where it is the one that was asked for. GitLab
    lists no more of a merge request's files than its operator's limits of a
    diff and does not say so there, so herald reads its count of them, and
    names no path where that is more than was listed or is no number, such
    as `1000+`. An answer of `404` to GitHub's statuses or rules, which
    Lunarlight reads as none, is refused, and so is a merge queue read as
    none of a repository GitHub does not show.
20. **A view's reads are Lunarlight's flows**: an owner's or a
    repository's open pull requests, one alone, its reviews and its changed
    files, a commit's statuses on Forgejo, the CI runs, pipelines and tasks a
    capacity overview counts, GitLab's merge trains and a failed pipeline's
    jobs, GitHub's security alerts, teams and their members, and an owner's
    newest pushed repositories. herald's own GraphQL queries are asked by its
    GraphQL client, at the `graphql` an owner source gives. Whose turn a pull
    request is, which review decides, what a check says, what is shown and to
    whom, and how much is read stay herald's.

    A listing of open pull requests is still asked a page at a time by
    herald, each page by its number and on the validators it was last
    answered with, and read by Lunarlight: its own relisting asks one page
    past the last to tell that nothing changed. GitHub's security alerts are
    paged by herald too, as Lunarlight asks for a page by its number after a
    full one that names no link, and GitHub documents no such number for its
    Dependabot alerts.

    herald reads six things itself. Lunarlight reads GitHub's check runs of
    a commit and its combined status together, so herald asks for the check
    runs alone, and for a base branch for each on its own validators. It
    asks for a GitLab base branch's newest pipeline, as Lunarlight lists
    pipelines by when they last changed, and for whether a GitLab group is
    there. It lists the groups under a GitLab group without reading the
    group itself first. GitLab's vulnerabilities are asked by herald's own
    query, which names no file a secret was found in (ADR-0067); Lunarlight's
    asks for it.
21. **The Actions settings and an import's secrets are asked through
    Lunarlight's flows**: whether a repository's or an organization's
    workflows may run and which actions (ADR-0117); and a GitLab token's own
    record and its user's role, a Forgejo token's access to the repository,
    GitHub's public key and a hook's configuration, and a secret written
    (ADR-0097). What the settings say of an action, `*` in a pattern
    included, what a write token must hold and whether a secret is replaced
    stay herald's.

    Whether a secret exists is told by the status of Lunarlight's request,
    as GitLab's answer echoes the value. On GitLab a variable found not to
    exist is made by the call that only makes one, and not by Lunarlight's
    `put_secret`, which replaces one that is there. Forgejo's Actions
    secrets are listed a page at a time by herald, which stops at the name
    it looks for, and read by Lunarlight until as many are read as the
    forge says it holds, or a page lists none.
22. **The static log's branch (ADR-0060) is read and written through
    Lunarlight's flows**, and herald keeps what each writing holds. A commit
    on the head the record names is `createCommitOnBranch`, one request of
    GitHub's GraphQL API that names the head it expects. A commit in place of
    what another wrote is made through the Git Data API on the head read, and
    the branch moved from that head alone by GraphQL. A branch that is not
    there is made at its first commit through the Git Data API. A commit
    made by `createCommitOnBranch` is the token's account's and signed by
    GitHub: on 2027-01-01 one made with a personal token showed as Verified,
    and one made through the Git Data API with the same token did not.

## Differences

| What | Before | Now |
|------|--------|-----|
| An App's installation or token answered as JSON that does not parse | the parser's detail, "missing field `id` at line 1 column 2" | "the forge's answer is not the JSON it should be" |
| `api = "HTTPS://ghe.example/api/v3"`, or one naming a user, a query or a fragment | loaded | refused at load |
| A refused address of the config that holds an `@`, a `?` or a `#` | quoted in the refusal | "an address kept back, as it may hold a password or a token," |
| An App's `api` ending in `/` | asked at `//app/installations` | asked at `/app/installations` |
| A narrowed token's `repositories` without an `id` or a `full_name`, an id past 2^53 - 1, or a permission whose level is no text | read | refused as not the JSON it should be |
| A minted token that is empty, or that a header cannot carry | failed at its first use | refused, "the forge answered with no token a header can carry" |
| `installation = <id>` past 2^53 - 1 | asked, and answered `404` | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| Whether a GitHub API is a GitHub Enterprise Server's, as a merge queue and `herald init` ask | its path ends in `/v3` | its origin is neither github.com's nor a GHE.com tenant's |
| A webhook to herald past a project's first hundred | not found, and registered again | found |
| A listing of webhooks cut short | said to hold none | refused, "it has more than herald reads, so whether one points at herald is not known" |
| `feed_page` from 101 to 200 | loaded | refused at load, "feed_page is at most 100; lower it" |
| An owner's feed whose event last read is gone | read back to an older event | read back up to `feed_pages` pages, and judged by the same older event |
| A 403 of GitLab or Forgejo whose `x-ratelimit-remaining` is 0 | a refusal | a rate limit |
| A `Retry-After` of a 403 that is no wait | a rate limit | a refusal, where nothing else says a limit |
| A record of the `repo-variables` store written again while another run removes it | said to be written, and lost | another run's change, and tried again |
| A 403 of GitHub's variables that is its rate limit | "the token cannot write the repository's variables" | "its rate limit was reached" |
| A repository given to the `repo-variables` store that is not `owner/name` | asked, and answered `404` | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| A new annotated tag of Forgejo or Gitea | its tag object read for its time | read from the listing, whose `created` is the tag's own time |
| A tag of GitHub that points at another tag's object | the first object read | followed to what it points at, its time and message the first object's |
| A tag of GitHub that points at a blob or a tree | refused, "the tag points at a blob, not a commit or a tag object" | refused, "the tag v1 has no time" |
| The registry named beside a GitHub Enterprise Server whose API is on a port | the host alone | the host and the port |
| A member GitHub's batch refuses, as an organization that asks a token for SAML does | "names no repository for member 0; the token may not reach it" | "refuses acme/api: " and what GitHub said |
| A part of a member GitHub could not answer, beside the rest of it | the rest read, the part taken as empty | the member refused with what GitHub said, and asked again the next poll |
| An error of a GraphQL answer that is of no one member | the data beside it read | the batch refused with what the forge said |
| A GraphQL answer with no data | "holds no data: " and the errors as JSON | "could not be read: the forge declined to do what was asked: " and what the forge said |
| A GraphQL error saying "rate limit" with no header beside it | an answer that could not be read | a rate limit |
| A tag GitHub names nothing it points at of | the member refused, "the tag v1 has no time" | left out |
| A repository GitHub's listing of tags shows none of | "holds no tags: " and the errors as JSON | "was answered with 404" |
| A releases listing or a release refused, by its status | the repository asked for next, and its refusal said where it was refused too | the listing's or the release's own refusal, and the repository not asked for |
| A repository answered without its full name or its web page | read, without them | refused as not the JSON it should be |
| A releases answer longer than `parse` | "could not be reached: ... larger than 4194304 bytes" | "is larger than the 4194304 bytes herald reads" |
| A release's tag that is `.` or `..` | not asked, "the tag \"..\" is empty or a dot segment, or holds one" | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| A releases listing answered `304` where no `ETag` or date was kept | taken as unchanged | refused, "was answered with 304" |
| A listing of an owner's packages, or of a project's images or their tags, whose next page is outside the API | asked for by its number | refused, "the listing's next page is outside the API it was asked of" |
| A last page of packages, images or tags that is full and names no link | the listing's end | one more page asked for |
| A GitHub package that names no `id` or type, or is linked to a repository that names no path | read | refused as not the JSON it should be |
| A GitLab package that names no version | the listing refused | left out |
| A GitLab project's images | listed | listed with how many tags each has, which GitLab counts |
| Forgejo's delivery of a package | announced nothing, "the package is linked to no repository", as Forgejo names the repository in the package alone | polls the source of the repository the package is linked to |
| A tag's or a package's delivery that is not the JSON its forge sends | announced nothing | refused as not the JSON it should be |
| A delivery whose JSON lacks a member | refused naming the member | refused as not the JSON it should be |
| A GitLab `Release Hook` whose body names another kind | refused naming the kind | read as the release its header names |
| A delivery of a release naming a repository of a blank name | refused | announced under the last name of its path |
| A repository's id above 9007199254740991 | read | refused as not the JSON it should be |
| A refusal GitHub's merge queue or GitLab's older cancel gives in a success's body | "GitHub refused it: ", "GitLab answered error: " | "the forge refused it: " |
| A merge request taken off a GitLab merge train | GitLab's version read first, and the call chosen by it | the call of GitLab 19.5 made, and the older one where it answers 404 or 405 |
| A pull request GitHub's read names no node id for, handed to a queue or taken out | not sent | read once more for its id, then sent |
| A merge or an update answered with a success that is not the JSON it should be | taken as done | read back |
| A head that is no full sha | sent | not sent |
| The role a refused person holds | "read or none", "access level 20" | "none", "read" or "triage" |
| The codes of a device answered with no `expires_in` | taken to last 15 minutes | refused |
| A device flow's refusal of its codes | what its answer lacks, or its status | the forge's own code for it, or its status |
| A GitHub sign-in whose `web` has a path | asked below it | refused |
| A token's record, a job, a run, a pull request, an installation or an App answered without a member its forge documents | read, without it | refused as not the JSON it should be |
| A merge queue's listing past its first page | asked for by its number | asked for by its `Link`, and refused where that is outside the API |
| A merge queue's listing the forge does not answer, or answers with what is not one | "the forge's open pull requests could not be reached", "is not one herald reads" | the address that did not answer, "could not be read: the forge's answer is not the JSON it should be" |
| The open pull requests of a merge queue | the last made first | the last changed first, each once |
| The check runs, commit statuses, pushes, diff versions, rules, files, App installations and queue entries a merge queue reads | the first 100 | the first 500 |
| A GitHub branch's rules | read once | read twice, once for whether they are whole |
| The comments of a Forgejo pull request | its timeline's | its comments', in one answer |
| The comments of a GitLab merge request with more than 500 notes | the newest 500, not whole | the oldest 500, not whole |
| A comment the forge names no change of | not edited on Forgejo, refused elsewhere | counted as edited, so it queues nothing |
| The statuses of a Forgejo head | one request | read until a page lists none |
| A head commit's message on GitHub | read from the Git commit | read from the commit, whose answer lists its files too |
| A label event, a comment or a review the forge names no id for | read, and its gesture refused as one without an id | the read refused as not the JSON it should be |
| A push entry of Forgejo's timeline whose body is not the JSON it should be | a push whose earlier head is unknown | the read refused |
| A Forgejo pull request whose title marks it as work in progress | a draft where Forgejo says so | a draft |
| An account on GitHub whose login ends in `[bot]`, or of which GitHub names no kind | a bot by its kind alone, or unsaid | a bot, or not one |
| An owner GitHub names as neither a user nor an organization | a personal repository's | unsaid, and judged by the repository's rules |
| A GitLab `squash_option` that is none herald knows | allows a squash | unsaid |
| GitHub's merge queue of a repository it says is not there | refused, "GitHub did not say the branch's merge queue" | refused, "the forge found no repository" |
| A GitHub branch with no merge queue | one request | one more, for whether GitHub shows the repository |
| The files of a GitLab merge request its operator's limits of a diff cut short | taken as every one | none named, so no path rule admits it; GitLab's count of them is one request more |
| GitHub's workflow files | listed by its contents API | listed by its Git trees API, and refused where it lists only a part |
| The failed GitLab pipelines a re-run is planned from | the newest made | the last changed |
| A branch, a login or an owner that is `.` or `..` in a merge queue's read | not asked, "the branch \"..\" is empty or a dot segment, or holds one" | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| A car on GitLab's merge train that holds no merge request | passed over | the read refused |
| A GitLab commit status without an id | the read refused | a check of its own |
| A role on Forgejo | by its `permission` | by its `role_name`, and by its `permission` where it gives none |
| GitHub's GraphQL API answering with an error | "GitHub did not say the branch's merge queue" | "the branch's merge queue could not be read: the forge declined to do what was asked", with what it said |
| A failed run the forge names no page of | the plan refused | planned with no page |
| A job past a run's first hundred | not found | found, up to ten pages |
| An owner view's GraphQL requests to GitHub where its source gives `graphql` | asked beside `api` | asked at `graphql` |
| A view's pull request, review, changed file, run, pipeline, task, team or repository, or a failed pipeline's job, answered without a member its forge documents, such as a pull request's `state` | read, without it | refused as not the JSON it should be |
| A view's answer that is not the JSON it should be | the parser's detail | "the forge's answer is not the JSON it should be" |
| A view's GraphQL answer, or a first page a view reads alone, longer than `parse` | "could not be reached: ... larger than 4194304 bytes" | "is larger than the 4194304 bytes herald reads" |
| A view's GraphQL answer with no data | "it names no repository the token may read", and for an owner no pull request shown | "the forge declined to do what was asked: " and what the forge said, and for an owner refused too |
| A view's GraphQL answer of data beside errors, with no request left and no error saying a limit was reached | a rate limit | read |
| A view's pull request on Forgejo whose title marks it as work in progress | a draft where Forgejo says so | a draft |
| A view's merge request a GitLab older than `draft` says is `work_in_progress` | not a draft | a draft |
| The changed files of a pull request where the forge counts more than its first page lists, as a Forgejo that lists at most 50 a page does | taken as every one | not every one |
| Who may see a repository, where a REST listing writes it in capitals | private | as it says |
| Who may see a repository its REST listing names with more than one visibility | as the first named, or as each page says | as the strictest |
| The pipelines a capacity overview counts of a GitLab project with more than a hundred of a status | the hundred last made | the hundred last changed |
| The failed jobs that name a failed GitLab base branch | the first hundred that failed | those that failed among the first hundred that failed or were cancelled |
| The newest pushed projects of a GitLab group | one shared with the group takes a place, and is not read | one shared with the group takes none |
| A first page a view reads alone whose `Link` is not written as RFC 8288 says | read | refused |
| A listing of an organization's teams, or of a team's members, past its first page | asked for by its number | asked for by its `Link`, and refused where that is outside the API |
| A GitLab account answered without an id, where a CODEOWNERS name is looked up | a person | looked up as a group |
| A Forgejo base branch, or a team, named `.` or `..` in a view's read | the branch asked for, the team refused as "empty or a dot segment, or holds one" | not asked, "it names nothing the forge has; check the names and ids the config gives" |
| The Actions settings, a token's record or role, a hook's configuration or a list of secrets that is not the JSON it should be | the parser's detail | "the forge's answer is not the JSON it should be" |
| A GitLab token's record that names no `name` or no `scopes` | read, and one of no `scopes` refused as "it holds no scope" | refused as not the JSON it should be |
| A GitLab token's record whose `granular_scopes` is `null` | refused as not the JSON it should be | holds none |
| A public key of GitHub's that is not base64, or not of 32 bytes | "is not base64", or "a secret could not be sealed: the public key is 3 bytes long", once the hook and the secret were read | refused as not the JSON it should be, before either is read |
| An Actions secret on a Forgejo that lists fewer than 50 a page, past its first page | not found, and replaced without `--replace` | found, and kept |
| A Forgejo's Actions secrets whose last page is not full, where the forge does not say how many it holds | the listing's end | one more page asked for |
| The Actions settings' token, or an import's write token, that a header cannot carry | failed at its first request | not asked, "the credential is empty, or holds a character its header cannot carry as it is written" |
| An import's `--api` that names a user, a query or a fragment, with a GitLab or Forgejo write token | asked | not asked, "the API's address is not a web address that names no user, no query and no fragment" |
| The Actions settings answered with a success other than 200 | "GitHub answered 203" | read |
| A commit of the static log on the head herald wrote last | four requests of the Git Data API after the head is read; unsigned with a personal token | one of the GraphQL API; signed by GitHub, which is its committer |
| A commit of the static log where another wrote the branch | the branch moved to it where it follows its head | the branch moved to it from the head read alone, and the branch read again where GitHub does not say it moved |
| The static log's branch, where `[federation.pages] api` serves no GraphQL API beside its REST API | written | made, and no later commit written to it |
| Why the static log's branch was not read or written | "GitHub answered 500 for the branch's head of the static log", or for the tree, the commit or the branch; "GitHub's answer for the tree could not be read" | "the static log's branch was answered with 500", with what to do where herald knows it; "the static log's branch could not be read: …", with GitHub's own words where it gives them |

GitHub's documented answers hold every field the fifth row names. On
2026-12-28 the listing's time was the tagger's for each of 20 annotated tags
of five repositories on Codeberg and gitea.com, and not their commit's for 17. A token
kept in the store is read, sealed and named as before.

## Alternatives

- **herald reads each answer itself beside Lunarlight's flow**, to keep the
  parser's detail. It keeps the types the move removes, for a detail
  GitHub's own answers never cause. Rejected by the owner on 2026-12-26.
- **An odd `api` refused when a token is minted.** A run then fails at a
  round for what the config says at load. Rejected by the owner on
  2026-12-26.
- **herald's own reading of a token's answer, and its own `/v3` rule**,
  beside Lunarlight's, so that the fifth to eighth rows of the table keep
  what they were. Rejected by the owner on 2026-12-26.
- **Lunarlight's own sentences.** They are worded for every consumer, and
  quote what the forge said, which herald's refusals do not.

## Consequences

- `herald-wire`, `herald-sources-forge`, `herald-store-repo-variables` and
  `herald` name `lunarlight-forge`, and `herald-arch` allows it to the kits,
  the sources and the stores, and holds a driver to no list.
- herald holds no JWT header, claims or installation answer of its own but
  the `app_id` of decision 7.
