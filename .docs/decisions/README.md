# Architecture Decision Records

An ADR records a decision where a reasonable engineer could have chosen
otherwise. It gives the alternatives and why they lost, so that revisiting the
decision starts from evidence rather than from scratch. Together with the
[README](../../README.md), the ADRs are the whole of herald's design. There is
no separate requirements document, and there are no requirement IDs.

## The index

The index of every ADR, by number, title and status, is generated from the
records themselves and published on herald's site:
[nightworksio.github.io/herald/decisions.html](https://nightworksio.github.io/herald/decisions.html).
No file in the repository holds it, so no one file is edited by every pull
request that adds or amends an ADR. This folder lists the records by their
file names.

## Rules

1. **An ADR is immutable once Accepted.** To change a decision, write a new
   ADR that supersedes the old one, and link the two both ways. Where a
   decision's text is amended in place, its Status line says what was
   amended and on which date, and names the ADR that amended it where one
   did.
2. **Numbers are permanent and never reused.**
3. **A pull request that implements a decision names it** in its body, so
   the squash commit on `main` carries the link.

## How an ADR is written

- **Its file** is `NNNN-<slug>.md`: its four-digit number, then a slug of
  its title in lowercase letters, digits and hyphens. The file keeps its
  name when the title is later amended.
- **It opens** with its title line, a blank line, its Status line and its
  date:

  ```markdown
  # ADR-NNNN: The decision, said as what is true once it is taken

  **Status:** Accepted
  **Date:** YYYY-MM-DD
  ```

- **Its Status line** starts with `Accepted` or `Superseded`. What later
  ADRs did to it follows, each part after a semicolon and linking the ADR
  that did it: `Accepted; decision 2 extended by [ADR-NNNN](NNNN-<slug>.md)`.

CI's `scripts` job runs `python3 .github/scripts/decisions.py check`. It
refuses a file in this folder, other than this README, whose name is not of
that form, whose first line is not its title naming the file's number, or
whose third line is not its Status line, and a number two files hold.
`python3 .github/scripts/decisions.py site <directory>` writes the index as
`<directory>/decisions.html`.
