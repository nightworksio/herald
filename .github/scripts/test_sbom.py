"""sbom.py: python3 -m unittest discover .github/scripts"""
import json
import unittest
import zlib

import sbom


def leb128(value: int) -> bytes:
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        out.append(byte | (0x80 if value else 0))
        if not value:
            return bytes(out)


def section(kind: int, body: bytes) -> bytes:
    return bytes([kind]) + leb128(len(body)) + body


def custom(name: str, payload: bytes) -> bytes:
    return section(sbom.CUSTOM, leb128(len(name)) + name.encode() + payload)


AUDIT = {
    "packages": [
        {"name": "herald-wasi", "version": "0.1.0", "source": "local", "dependencies": [1, 2], "root": True},
        {"name": "itoa", "version": "1.0.15", "source": "crates.io"},
        {"name": "cc", "version": "1.2.0", "source": "crates.io", "kind": "build"},
    ]
}


def module(*sections: bytes) -> bytes:
    return sbom.MODULE + b"".join(sections)


def audited(data: dict = AUDIT) -> bytes:
    return module(section(1, b"\x00"), custom(sbom.SECTION, zlib.compress(json.dumps(data).encode())))


class Reading(unittest.TestCase):
    def test_a_module_s_section_is_read(self):
        self.assertEqual(sbom.audit(audited()), AUDIT)

    def test_a_component_s_core_module_is_read(self):
        component = sbom.COMPONENT + section(sbom.CORE_MODULE, audited()) + section(sbom.CORE_MODULE, module())
        self.assertEqual(sbom.audit(component), AUDIT)

    def test_a_nested_component_is_read(self):
        inner = sbom.COMPONENT + section(sbom.CORE_MODULE, audited())
        self.assertEqual(sbom.audit(sbom.COMPONENT + section(sbom.NESTED_COMPONENT, inner)), AUDIT)

    def test_a_module_s_own_module_sections_are_not_read_as_modules(self):
        self.assertEqual(sbom.audit_sections(module(section(sbom.CORE_MODULE, audited()))), [])

    def test_another_custom_section_is_skipped(self):
        self.assertEqual(sbom.audit_sections(module(custom("name", b"herald"))), [])

    def test_a_file_without_audit_data_is_refused(self):
        empty = module()
        with self.assertRaisesRegex(sbom.Refused, "carries 0 .dep-v0 sections"):
            sbom.audit(empty)

    def test_two_sections_are_refused(self):
        component = sbom.COMPONENT + section(sbom.CORE_MODULE, audited()) + section(sbom.CORE_MODULE, audited())
        with self.assertRaisesRegex(sbom.Refused, "carries 2"):
            sbom.audit(component)

    def test_what_is_not_wasm_is_refused(self):
        with self.assertRaisesRegex(sbom.Refused, "neither a wasm module"):
            sbom.audit(b"\x7fELF\x02\x01\x01\x00")

    def test_a_section_past_the_end_is_refused(self):
        cut = sbom.MODULE + bytes([0]) + leb128(99)
        with self.assertRaisesRegex(sbom.Refused, "past the end"):
            sbom.audit(cut)

    def test_a_length_cut_short_is_refused(self):
        cut = sbom.MODULE + bytes([0, 0x80])
        with self.assertRaisesRegex(sbom.Refused, "inside its length"):
            sbom.audit(cut)

    def test_data_inflating_past_the_limit_is_refused(self):
        bomb = module(custom(sbom.SECTION, zlib.compress(b" " * (sbom.AUDIT_LIMIT + 1))))
        with self.assertRaisesRegex(sbom.Refused, "inflates past"):
            sbom.audit(bomb)


class CycloneDx(unittest.TestCase):
    def setUp(self):
        self.document = sbom.cyclonedx(AUDIT, "ab" * 32, "herald-component.wasm")

    def test_the_file_is_the_subject(self):
        self.assertEqual(
            self.document["metadata"]["component"],
            {"bom-ref": "file", "type": "file", "name": "herald-component.wasm", "version": f"sha256:{'ab' * 32}"},
        )
        self.assertEqual(self.document["specVersion"], sbom.SPEC_VERSION)

    def test_every_package_is_a_library_with_its_purl(self):
        self.assertEqual(
            [(c["name"], c["purl"]) for c in self.document["components"]],
            [("herald-wasi", "pkg:cargo/herald-wasi@0.1.0"), ("itoa", "pkg:cargo/itoa@1.0.15"), ("cc", "pkg:cargo/cc@1.2.0")],
        )

    def test_a_build_dependency_is_excluded_from_the_runtime(self):
        self.assertEqual([c.get("scope") for c in self.document["components"]], [None, None, "excluded"])

    def test_the_dependencies_follow_the_audit_data(self):
        self.assertEqual(
            self.document["dependencies"][0],
            {"ref": "local:herald-wasi@0.1.0", "dependsOn": ["crates.io:itoa@1.0.15", "crates.io:cc@1.2.0"]},
        )

    def test_the_serial_number_follows_the_file(self):
        self.assertEqual(self.document["serialNumber"], sbom.cyclonedx(AUDIT, "ab" * 32, "x")["serialNumber"])
        self.assertNotEqual(self.document["serialNumber"], sbom.cyclonedx(AUDIT, "cd" * 32, "x")["serialNumber"])

    def test_no_root_is_refused(self):
        rootless = {"packages": AUDIT["packages"][1:]}
        with self.assertRaisesRegex(sbom.Refused, "0 root packages"):
            sbom.cyclonedx(rootless, "ab", "x")

    def test_a_package_listed_twice_is_refused(self):
        doubled = {"packages": [*AUDIT["packages"], AUDIT["packages"][1]]}
        with self.assertRaisesRegex(sbom.Refused, "twice"):
            sbom.cyclonedx(doubled, "ab", "x")


class Inside(unittest.TestCase):
    def test_a_path_in_the_working_directory_passes(self):
        self.assertTrue(sbom.inside("sbom.json").endswith("sbom.json"))

    def test_a_path_outside_it_is_refused(self):
        with self.assertRaisesRegex(sbom.Refused, "outside the working directory"):
            sbom.inside("/")


class Check(unittest.TestCase):
    def test_a_cyclonedx_with_the_root_and_more_passes(self):
        self.assertEqual(sbom.check(sbom.cyclonedx(AUDIT, "ab", "x"), "herald-wasi"), 3)

    def test_an_spdx_with_the_root_and_more_passes(self):
        spdx = {"spdxVersion": "SPDX-2.3", "packages": [{"name": "herald"}, {"name": "itoa"}]}
        self.assertEqual(sbom.check(spdx, "herald"), 2)

    def test_an_sbom_without_the_root_is_refused(self):
        document = sbom.cyclonedx(AUDIT, "ab", "x")
        with self.assertRaisesRegex(sbom.Refused, "does not list herald"):
            sbom.check(document, "herald")

    def test_an_sbom_of_the_root_alone_is_refused(self):
        with self.assertRaisesRegex(sbom.Refused, "nothing it is built from"):
            sbom.check({"spdxVersion": "SPDX-2.3", "packages": [{"name": "herald"}]}, "herald")

    def test_the_root_at_the_given_version_passes(self):
        spdx = {
            "spdxVersion": "SPDX-2.3",
            "packages": [
                {"name": "herald", "versionInfo": "sha256:ab"},
                {"name": "herald", "versionInfo": "0.1.1"},
                {"name": "itoa", "versionInfo": "1.0.0"},
            ],
        }
        self.assertEqual(sbom.check(spdx, "herald", "0.1.1"), 3)
        self.assertEqual(sbom.check(sbom.cyclonedx(AUDIT, "ab", "x"), "herald-wasi", "0.1.0"), 3)

    def test_the_root_at_another_version_is_refused(self):
        spdx = {
            "spdxVersion": "SPDX-2.3",
            "packages": [{"name": "herald", "versionInfo": "0.0.0"}, {"name": "itoa", "versionInfo": "0.1.1"}],
        }
        with self.assertRaisesRegex(sbom.Refused, "lists herald at 0.0.0, not 0.1.1"):
            sbom.check(spdx, "herald", "0.1.1")

    def test_another_document_is_refused(self):
        with self.assertRaisesRegex(sbom.Refused, "neither an SPDX"):
            sbom.check({"packages": []}, "herald")


if __name__ == "__main__":
    unittest.main()
