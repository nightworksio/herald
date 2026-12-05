#!/usr/bin/env python3
"""The SBOMs of herald's release files (ADR-0101).

Usage:
  sbom.py cyclonedx  prints a CycloneDX JSON of the dependency list that
                     `cargo auditable` embedded in the wasm module or
                     component WASM names
  sbom.py check      refuses the SPDX or CycloneDX JSON SBOM names where it
                     does not list the crate CRATE and at least one other
                     package, or, given TAG, does not list CRATE at TAG's
                     version (ADR-0113)

syft reads the audit data of ELF, PE and Mach-O binaries but not of wasm, so
the wasm module and the components take their CycloneDX from here and their
SPDX from `syft convert`. Each refuses with exit code 2 and says why.
"""
import hashlib
import json
import os
import sys
import uuid
import zlib

import release

SECTION = ".dep-v0"
MODULE = b"\0asm\x01\0\0\0"
COMPONENT = b"\0asm\x0d\0\x01\0"
CUSTOM, CORE_MODULE, NESTED_COMPONENT = 0, 1, 4
AUDIT_LIMIT = 8 * 1024 * 1024
CRATES_IO = "crates.io"
SPEC_VERSION = "1.6"


class Refused(Exception):
    """A file or SBOM the release cannot ship."""


def _leb128(data: bytes, at: int) -> tuple[int, int]:
    value = shift = 0
    while True:
        if at >= len(data):
            raise Refused("a wasm section ends inside its length.")
        byte = data[at]
        at += 1
        value |= (byte & 0x7F) << shift
        shift += 7
        if not byte & 0x80:
            return value, at


def audit_sections(wasm: bytes) -> list[bytes]:
    """Every `.dep-v0` custom section's payload in a wasm module, or in each
    core module and nested component of a component."""
    if wasm[:8] not in (MODULE, COMPONENT):
        raise Refused("the file is neither a wasm module nor a component.")
    component = wasm[:8] == COMPONENT
    found = []
    at = 8
    while at < len(wasm):
        section = wasm[at]
        size, start = _leb128(wasm, at + 1)
        end = start + size
        if end > len(wasm):
            raise Refused("a wasm section runs past the end of the file.")
        body = wasm[start:end]
        if section == CUSTOM:
            length, name_end = _leb128(body, 0)
            if body[name_end:name_end + length] == SECTION.encode():
                found.append(body[name_end + length:])
        elif component and section in (CORE_MODULE, NESTED_COMPONENT):
            found.extend(audit_sections(body))
        at = end
    return found


def audit(wasm: bytes) -> dict:
    """The one dependency list the file carries."""
    sections = audit_sections(wasm)
    if len(sections) != 1:
        raise Refused(f"the file carries {len(sections)} {SECTION} sections, not one: build it with cargo auditable.")
    inflater = zlib.decompressobj()
    text = inflater.decompress(sections[0], AUDIT_LIMIT)
    if inflater.unconsumed_tail:
        raise Refused(f"the {SECTION} section inflates past {AUDIT_LIMIT} bytes.")
    return json.loads(text)


def _reference(package: dict) -> str:
    return f"{package.get('source', CRATES_IO)}:{package['name']}@{package['version']}"


def _component(package: dict) -> dict:
    component = {
        "type": "library",
        "bom-ref": _reference(package),
        "name": package["name"],
        "version": package["version"],
        "purl": f"pkg:cargo/{package['name']}@{package['version']}",
    }
    if package.get("kind") == "build":
        component["scope"] = "excluded"
    return component


def cyclonedx(data: dict, digest: str, name: str) -> dict:
    """A CycloneDX document of the audit data, about the file `name`, laid
    out as syft lays out a binary's."""
    packages = data.get("packages", [])
    roots = [package for package in packages if package.get("root")]
    if len(roots) != 1:
        raise Refused(f"the audit data names {len(roots)} root packages, not one.")
    references = [_reference(package) for package in packages]
    if len(set(references)) != len(references):
        raise Refused("the audit data lists one package twice.")
    return {
        "bomFormat": "CycloneDX",
        "specVersion": SPEC_VERSION,
        "serialNumber": uuid.uuid5(uuid.NAMESPACE_URL, f"sha256:{digest}").urn,
        "version": 1,
        "metadata": {"component": {"bom-ref": "file", "type": "file", "name": name, "version": f"sha256:{digest}"}},
        "components": [_component(package) for package in packages],
        "dependencies": [
            {"ref": references[index], "dependsOn": [references[child] for child in package.get("dependencies", [])]}
            for index, package in enumerate(packages)
        ],
    }


def listed(sbom: dict) -> list[tuple[str, str]]:
    """The name and version of every package an SPDX or CycloneDX document lists."""
    if sbom.get("bomFormat") == "CycloneDX":
        return [
            (component["name"], component.get("version", ""))
            for component in sbom.get("components", [])
            if "name" in component
        ]
    if str(sbom.get("spdxVersion", "")).startswith("SPDX-"):
        return [(package["name"], package.get("versionInfo", "")) for package in sbom.get("packages", [])]
    raise Refused("the file is neither an SPDX nor a CycloneDX JSON.")


def check(sbom: dict, root: str, version: str = "") -> int:
    """How many packages the SBOM lists, refusing one without the root crate,
    without any other package, or, where a version is given, without the
    root crate at that version."""
    packages = listed(sbom)
    names = [name for name, _ in packages]
    if root not in names:
        raise Refused(f"the SBOM does not list {root}.")
    if len(names) < 2:
        raise Refused(f"the SBOM lists {root} and nothing it is built from.")
    if version and (root, version) not in packages:
        found = sorted(listed_version for name, listed_version in packages if name == root)
        raise Refused(f"the SBOM lists {root} at {', '.join(found)}, not {version}.")
    return len(names)


def inside(path: str) -> str:
    """The path, refused where it resolves outside the working directory."""
    base = os.path.realpath(os.getcwd())
    resolved = os.path.realpath(path)
    if os.path.commonpath((base, resolved)) != base:
        raise Refused("the path lies outside the working directory.")
    return resolved


def main(argv: list[str]) -> int:
    command = argv[1] if len(argv) == 2 else ""
    try:
        if command == "cyclonedx":
            path = inside(os.environ["WASM"])
            with open(path, "rb") as file:
                wasm = file.read()
            document = cyclonedx(audit(wasm), hashlib.sha256(wasm).hexdigest(), os.path.basename(path))
            json.dump(document, sys.stdout, indent=2)
            sys.stdout.write("\n")
            return 0
        if command == "check":
            path = inside(os.environ["SBOM"])
            with open(path, encoding="utf-8") as file:
                tag = os.environ.get("TAG", "")
                count = check(json.load(file), os.environ["CRATE"], release.spelled(tag) if tag else "")
            print(f"{os.path.basename(path)} lists {count} packages.")
            return 0
    except (Refused, release.Refused) as refused:
        print(f"::error::sbom.py {command}: {refused}", file=sys.stderr)
        return 2
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv))
