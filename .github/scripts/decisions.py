#!/usr/bin/env python3
"""herald's decision records and their index (ADR-0008 decision 8).

Usage:
  decisions.py check       refuses the records under .docs/decisions where
                           one breaks the form the folder's README gives
  decisions.py site DIR    writes the index of the records, by number,
                           title and status, as DIR/decisions.html, a page
                           of the gallery's site (ADR-0095 decision 6)

A record's file is NNNN-<slug>.md, its first line `# ADR-NNNN: <title>`
naming the file's number, its second blank and its third its Status line,
`**Status:** ` and a status starting with one of STATUSES. No two records
hold one number. Every other file in the folder is README.md. Each command
reads every record and refuses with exit code 2, saying what is wrong with
each one that breaks the form.
"""
import html
import pathlib
import posixpath
import re
import sys
from typing import NamedTuple

import release

ROOT = pathlib.Path(__file__).resolve().parents[2]
DECISIONS = ".docs/decisions"
README = "README.md"
FILE = re.compile(r"(?P<number>\d{4})-[a-z0-9]+(?:-[a-z0-9]+)*\.md")
TITLE = re.compile(r"# ADR-(?P<number>\d{4}): (?P<title>\S.*)")
STATUSES = ("Accepted", "Superseded")
STATUS = re.compile(r"\*\*Status:\*\* (?P<status>(?:" + "|".join(STATUSES) + r")\b.*)")
INLINE = re.compile(r"`(?P<code>[^`]+)`|\[(?P<text>[^\]]+)\]\((?P<url>[^)\s]+)\)")
REPOSITORY = "https://github.com/nightworksio/herald"
SOURCE = f"{REPOSITORY}/blob/main"
FOLDER = f"{REPOSITORY}/tree/main/{DECISIONS}"
PAGE = "decisions.html"
STYLESHEET = "style.css"


class Decision(NamedTuple):
    """One record: its number, its file's name, its title and its status,
    each as the record writes it."""
    number: str
    file: str
    title: str
    status: str


def read(name: str, text: str) -> tuple[Decision | None, list[str]]:
    """The record `text` holds, the file `name`, and what is wrong with it."""
    named = FILE.fullmatch(name)
    if not named:
        return None, [f"{name}: the file is not named NNNN-<slug>.md, in lowercase letters, digits and hyphens."]
    lines = text.split("\n")
    head = lines[:3] + [""] * (3 - len(lines[:3]))
    wrong = []
    titled = TITLE.fullmatch(head[0])
    if not titled:
        wrong.append(f"{name}: the first line is not `# ADR-NNNN: <title>`.")
    elif titled["number"] != named["number"]:
        wrong.append(f"{name}: the title names ADR-{titled['number']}, where the file is {named['number']}.")
    if head[1]:
        wrong.append(f"{name}: the second line is not blank.")
    stated = STATUS.fullmatch(head[2])
    if not stated:
        wrong.append(f"{name}: the third line is not `**Status:** ` and a status starting with {' or '.join(STATUSES)}.")
    if wrong:
        return None, wrong
    return Decision(named["number"], name, titled["title"], stated["status"]), []


def decisions(files: dict[str, str]) -> list[Decision]:
    """The records `files` holds, by their names, in the order of their
    numbers; refused where one breaks the form or two hold one number."""
    found, wrong, holders = [], [], {}
    for name in sorted(files):
        if name == README:
            continue
        decision, problems = read(name, files[name])
        wrong += problems
        if decision:
            found.append(decision)
            holders.setdefault(decision.number, []).append(name)
    wrong += [f"ADR-{number} is held by {' and '.join(names)}." for number, names in holders.items() if len(names) > 1]
    if wrong:
        raise release.Refused("\n".join(wrong))
    return found


def inline(text: str, file: str) -> str:
    """`text`, Markdown from the record `file`, as HTML: its code spans as
    code, its links as links, each one relative to the folder made the
    record's on GitHub, and everything else escaped."""
    built, at = [], 0
    for found in INLINE.finditer(text):
        built.append(html.escape(text[at:found.start()]))
        if found["code"] is not None:
            built.append(f"<code>{html.escape(found['code'])}</code>")
        else:
            built.append(f'<a href="{html.escape(linked(found["url"], file))}">{inline(found["text"], file)}</a>')
        at = found.end()
    built.append(html.escape(text[at:]))
    return "".join(built)


def linked(url: str, file: str) -> str:
    """`url`, written in the record `file`, as an absolute URL."""
    if "://" in url or url.startswith("mailto:"):
        return url
    if url.startswith("#"):
        return f"{SOURCE}/{DECISIONS}/{file}{url}"
    return f"{SOURCE}/{posixpath.normpath(posixpath.join(DECISIONS, url))}"


def page(found: list[Decision]) -> str:
    """The index of the records `found`, as a page of the gallery's site."""
    rows = "".join(
        f'<tr><td><a href="{SOURCE}/{DECISIONS}/{decision.file}">{decision.number}</a></td>'
        f"<td>{inline(decision.title, decision.file)}</td>"
        f"<td>{inline(decision.status, decision.file)}</td></tr>\n"
        for decision in found
    )
    return (
        '<!DOCTYPE html>\n<html lang="en">\n<head>\n<meta charset="utf-8">\n'
        '<meta name="viewport" content="width=device-width, initial-scale=1">\n'
        f'<title>herald decisions</title>\n<link rel="stylesheet" href="{STYLESHEET}">\n</head>\n<body>\n'
        "<h1>herald decisions</h1>\n"
        f'<p>Every architecture decision record in <a href="{FOLDER}">{DECISIONS}</a>, '
        f'by number, generated from the records on <code>main</code>. How they are written: '
        f'<a href="{SOURCE}/{DECISIONS}/{README}">the folder\'s README</a>.</p>\n'
        "<table>\n<thead><tr><th>#</th><th>Decision</th><th>Status</th></tr></thead>\n<tbody>\n"
        f"{rows}</tbody>\n</table>\n</body>\n</html>\n"
    )


def files(root: pathlib.Path) -> dict[str, str]:
    """Each file in the decisions' folder under `root`, by its name."""
    return {path.name: path.read_text(encoding="utf-8") for path in (root / DECISIONS).iterdir() if path.is_file()}


def main(arguments: list[str]) -> int:
    if arguments != ["check"] and (len(arguments) != 2 or arguments[0] != "site"):
        print("usage: decisions.py check | decisions.py site DIR", file=sys.stderr)
        return 2
    try:
        found = decisions(files(ROOT))
    except release.Refused as refused:
        print(refused, file=sys.stderr)
        return 2
    if arguments[0] == "site":
        directory = pathlib.Path(arguments[1])
        directory.mkdir(parents=True, exist_ok=True)
        (directory / PAGE).write_text(page(found), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
