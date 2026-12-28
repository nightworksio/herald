# Registries

A registry source announces a package's versions, or an image's tags
([ADR-0003](decisions/0003-every-source-becomes-one-neutral-event.md)).
This page holds PyPI, a package not yet published, a namespace's
packages, an owner's ghcr images and an image on any OCI registry.

## Python packages

`kind = "pypi"` takes one project's versions from PyPI, or from any
Python index serving the Simple API's JSON form at version 1.1 or later:

```toml
[sources.dateutil]
kind = "pypi"
package = "python-dateutil"
```

`api` names another index by its Simple API base
(`https://pypi.org/simple` where absent), and `username` with `token`
signs in to a private one as HTTP Basic. An index that gives a version no
upload time fails the poll. A version is announced once a
file of it not yanked is uploaded, at that file's upload time, and takes
the identity `pypi/<normalised name>/<version>`; a PEP 440 pre-release
such as `1.0rc1` is told as one.

## A package not yet published

A registry source naming one `package` fails its poll where the registry
has no such package. `unpublished = "wait"` reads that as nothing yet, for
a package configured before its first release: each poll says it waits,
and the first poll that finds versions announces them. The wait lasts
`unpublished_window` ("30d", at most "365d") from the poll that first
finds the package missing, and a poll past it fails. A package whose
versions the source has seen fails once it is gone, either way, and
`herald doctor --online` names a missing package as a note where its
source waits and as a gap where it does not. An `oci` source naming one
`repository` takes the same two keys and waits for its first tag where
the registry answers that it has no such repository; ghcr.io answers an
anonymous pull of a missing image as it does a private one, so there it
fails as before.

## Every package of a namespace

A registry source gives its registry's namespace key in place of
`package` to take every package of the namespace, each polled on its own
as an owner's repositories are:

```toml
[sources.acme]
kind = "npm"
scope = "@acme"
exclude = ["*-internal"]
```

npm takes `scope`, Packagist `vendor`, crates.io `owner` (`user:<login>` or
`team:github:<org>:<team>`) and Docker Hub `namespace`. `include` and
`exclude` choose packages by name, as globs. A listing reads at most
`most_listed` packages (10000) and keeps at most `most_members` (1000, at
most 100000), refusing the round over either, and a package that leaves
is kept `keep_members` ("30d") before its cursor is forgotten. Each
package's events take the identity and project a source of that package
gives.

npm lists `@scope/*` packages of the scope's organization;
`unscoped = true` takes its unscoped packages too. Where npm refuses the
listing, give a token that may read the organization, or name packages
one by one. Packagist lists a vendor through `/packages/list.json` at
`listing_api` (`https://packagist.org`), the one origin the source reaches
beside `api`, and never sends its token there; `listing = "composer"`
lists a Composer repository's `packages.json` at `api` instead, as
Private Packagist and Satis serve it. crates.io and Docker Hub list page
by page, `listed_page` (100, at most 100) to a page. Docker Hub lists at
most 100 of a namespace's repositories without a sign-in, so a larger
namespace needs `username` and `token`, a personal access token that may
read public repositories; `herald doctor --online` counts the namespace's
repositories and checks the token's exchange. A Packagist or
Docker Hub listing that names a package outside the vendor or namespace
fails, keeping the packages last listed, and `herald doctor --online`
names it. A listed name that is not a package's name, as
`package` takes one, fails the listing the same way.

Docker Hub names each repository's visibility. Elsewhere a package is
public where the source has no token and private where it has one, as a
token may list private packages, and so is a package a source names on
its own; `visibility = "public"` declares them public. Docker Hub tags
take the identity `docker.io/<namespace>/<repository>/<tag>`, the one a
forge's container package and any other source of the image share.

## An owner's container images

`kind = "ghcr"` takes a GitHub owner's container images, each polled on its
own and announced as the project of the repository it is linked to:

```toml
[sources.images]
kind = "ghcr"
owner = "nightworksio"
token = { secret = "GITHUB_TOKEN" }
```

GitHub lists packages only with a token that may read them; an image a
repository's source names is read through the registry, where its
`packages_through = "registry"`, with no token for a public image and
with a job's `GITHUB_TOKEN` for a private one its repository may read, or
by an `oci` source of `https://ghcr.io`. `api` names a
GitHub Enterprise Server or a GHE.com tenant, and `registry` the host the
images are named on (ghcr.io, or `containers.<host>` beside `api`, where
absent). `include` and `exclude` choose images by name, `visibility`
(`["public"]`) by who may see them, and `moving` (`["latest", "sha256-*"]`) names the
tags never announced. A listing reads at most `most_packages` images
(1000, at most 100000), and an image that leaves is kept `keep_members`
("30d"). Each tag takes the identity `<registry>/<owner>/<image>/<tag>`, the
one a repository's `package` signal gives, so a route announces it once.

An image linked to a repository announces as that repository's project:
`project`, a template over its `repository.*` and the image's name as
`image`, or the repository's name. It may share the project with the
repository's own source; any other source announcing as it withholds the
image's events, so two images of one repository each take a project of
their own with `project = "{{ repository.name }}-{{ image }}"`. An image linked to none
announces as its own name. An image is seen as the stricter of its own
visibility and its repository's; `package_visibility = "package"` lets the
image's own decide.

## An image on any registry

`kind = "oci"` takes an image's tags on any registry that serves the OCI
Distribution API, such as GitLab's, Quay, Harbor or a self-hosted one:

```toml
[sources.app]
kind = "oci"
registry = "https://registry.gitlab.com"
repository = "acme/app"
auth = "https://gitlab.com"
```

`catalog = true` instead takes every repository the registry's catalog
lists, each polled on its own, chosen by `include` and `exclude` globs on
its full path. The registry lists tags with no time, so the cursor
remembers every tag: the first poll records them all without announcing
any, and each later poll reads at most `page` new tags. A tag's time is its
image's `org.opencontainers.image.created` annotation, or else its config's
`created`, or else the time the tag was first seen; a time more than five
minutes past herald's own clock is not believed. A tag created before the
newest one announced is recorded without being announced. A listing reads at
most `most_tags` tags (10000, at most 100000). Where `most_tags` is not set
and the store keeps smaller records, such as git-branch or deno-kv, it is as
many as one record holds, and `herald doctor` names the number. `moving`
(`["latest", "sha256-*"]`) names the tags never announced.

A token is fetched only from the registry's own origin or from `auth`
(`https://auth.docker.io` for Docker Hub's registry). `username` and `token`
read a private repository. A config blob is followed only to an origin
`blobs` names: by default Docker Hub's and GitHub's CDNs for their
registries. `herald doctor --online` names a token service or a blob origin
the source may not reach. Each tag takes the identity
`<registry_name>/<repository>/<tag>`, where `registry_name` is the registry's
host (`docker.io` for Docker Hub's), so a route taking the same image from
Docker Hub, ghcr or a repository's `package` signal announces it once.
