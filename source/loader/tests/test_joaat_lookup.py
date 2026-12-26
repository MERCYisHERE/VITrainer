"""unittest coverage for tools/joaat_lookup.py.

Vectors come from the GTA VI 1.0.2.1 notes in docs/re-deep. JOAAT32 lower is
the ASCII-folded RAGE hash. JOAAT32 exact is the case-sensitive literal hash
stored on parEnumData (WANTED_CLEAN, DT_PoliceAutomobile, EXP_TAG_GRENADE).
"""

from __future__ import annotations

import ast
import importlib.util
import json
import re
import struct
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "joaat_lookup.py"
DOCS = ROOT / "docs" / "re-deep"

IDENT = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{2,96}$")
HEX32 = re.compile(r"^0x[0-9A-Fa-f]{1,8}$")
STDLIB = {
    "__future__",
    "argparse",
    "json",
    "re",
    "struct",
    "sys",
    "pathlib",
}


def load_tool():
    spec = importlib.util.spec_from_file_location("joaat_lookup", TOOL)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load joaat_lookup")
    module = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


def run_tool(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )


def make_pe(sections: list[tuple[str, bytes]]) -> bytes:
    """Minimal PE large enough for the section walker. Raw bytes are packed as given."""
    pe_off = 0x80
    opt_size = 96
    count = len(sections)
    sec_off = pe_off + 4 + 20 + opt_size
    cursor = sec_off + count * 40
    blob = bytearray(cursor)
    blob[0:2] = b"MZ"
    struct.pack_into("<I", blob, 0x3C, pe_off)
    blob[pe_off:pe_off + 4] = b"PE\x00\x00"
    struct.pack_into("<HHIIIHH", blob, pe_off + 4, 0x8664, count, 0, 0, 0, opt_size, 0x22)
    struct.pack_into("<H", blob, pe_off + 24, 0x20B)
    placed: list[tuple[int, bytes]] = []
    for _name, content in sections:
        placed.append((cursor, content))
        cursor += len(content)
    blob.extend(b"\x00" * (cursor - len(blob)))
    for index, (name, content) in enumerate(sections):
        off = sec_off + index * 40
        raw_name = name.encode("ascii")[:8]
        blob[off:off + len(raw_name)] = raw_name
        raw_ptr, raw = placed[index]
        struct.pack_into("<IIII", blob, off + 8, len(content), 0x1000 * (index + 1), len(content), raw_ptr)
        blob[raw_ptr:raw_ptr + len(raw)] = raw
    return bytes(blob)


def line_fields(line: str) -> tuple[int, str, str]:
    match = re.fullmatch(r"0x([0-9A-Fa-f]{8}) lower=(\S*) exact=(\S*)", line.strip())
    if match is None:
        raise AssertionError(f"bad resolve line: {line!r}")
    return int(match.group(1), 16), match.group(2), match.group(3)


class TestJoaatVectors(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = load_tool()

    def test_stdlib_only(self) -> None:
        tree = ast.parse(TOOL.read_text(encoding="utf-8"))
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                for alias in node.names:
                    self.assertIn(alias.name.split(".")[0], STDLIB)
            elif isinstance(node, ast.ImportFrom):
                self.assertIsNotNone(node.module)
                assert node.module is not None
                self.assertIn(node.module.split(".")[0], STDLIB)

    def test_known_constants(self) -> None:
        mod = self.mod
        self.assertEqual(mod.joaat32_exact(""), 0)
        self.assertEqual(mod.joaat32_lower(""), 0)
        self.assertEqual(mod.joaat32_exact("WANTED_CLEAN"), 0xF9A85C87)
        self.assertEqual(mod.joaat32_lower("WANTED_CLEAN"), 0x45A872C3)
        self.assertNotEqual(mod.joaat32_exact("WANTED_CLEAN"), mod.joaat32_lower("WANTED_CLEAN"))
        self.assertEqual(mod.joaat32_exact("DT_PoliceAutomobile"), 0x93DB01C6)
        self.assertNotEqual(
            mod.joaat32_exact("DT_PoliceAutomobile"),
            mod.joaat32_lower("DT_PoliceAutomobile"),
        )
        self.assertEqual(mod.joaat32_exact("EXP_TAG_GRENADE"), 0x13DC33EC)
        self.assertEqual(mod.joaat32_lower("EXP_TAG_GRENADE"), 0x8A81EE87)
        self.assertEqual(mod.joaat32_lower("exp_tag_grenade"), 0x8A81EE87)
        self.assertEqual(mod.joaat32_exact("exp_tag_grenade"), 0x8A81EE87)
        self.assertEqual(mod.joaat32_lower("player_jason"), 0x072B3FF4)
        self.assertEqual(mod.joaat32_exact("player_jason"), 0x072B3FF4)
        self.assertEqual(mod.joaat32_lower("AbC"), mod.joaat32_lower("abc"))
        self.assertNotEqual(mod.joaat32_exact("AbC"), mod.joaat32_exact("abc"))
        self.assertEqual(mod.joaat32_exact("WitnessInformation"), 0x2DD328F8)
        self.assertEqual(mod.joaat32_exact("Flags"), 0x4B621302)

    def test_documented_re_deep_hashes(self) -> None:
        mod = self.mod
        lower_hits = 0
        exact_hits = 0
        par_hits = 0
        saw_wanted = False
        saw_dispatch = False
        saw_grenade = False

        def walk(node: object, case_sensitive: bool) -> None:
            nonlocal lower_hits, exact_hits, par_hits, saw_wanted, saw_dispatch, saw_grenade
            if isinstance(node, dict):
                local = case_sensitive
                note = node.get("hash_algorithm")
                if isinstance(note, str) and "case-sensitive" in note.lower():
                    local = True
                name = node.get("name")
                if isinstance(name, str) and IDENT.fullmatch(name):
                    lower = node.get("joaat32_lower")
                    if isinstance(lower, str) and HEX32.fullmatch(lower):
                        self.assertEqual(mod.joaat32_lower(name), int(lower, 16), name)
                        lower_hits += 1
                        if name == "EXP_TAG_GRENADE":
                            saw_grenade = True
                    sensitive = node.get("joaat32_case_sensitive")
                    if isinstance(sensitive, str) and HEX32.fullmatch(sensitive):
                        self.assertEqual(mod.joaat32_exact(name), int(sensitive, 16), name)
                        exact_hits += 1
                    generic = node.get("joaat32")
                    if (
                        isinstance(generic, str)
                        and HEX32.fullmatch(generic)
                        and "joaat32_lower" not in node
                    ):
                        expected = int(generic, 16)
                        self.assertTrue(
                            mod.joaat32_lower(name) == expected or mod.joaat32_exact(name) == expected,
                            name,
                        )
                    name_hash = node.get("name_hash")
                    if isinstance(name_hash, str) and HEX32.fullmatch(name_hash):
                        expected = int(name_hash, 16)
                        self.assertTrue(
                            mod.joaat32_exact(name) == expected or mod.joaat32_lower(name) == expected,
                            name,
                        )
                    if local and isinstance(node.get("hash"), str) and HEX32.fullmatch(node["hash"]):
                        self.assertEqual(mod.joaat32_exact(name), int(node["hash"], 16), name)
                        par_hits += 1
                        if name == "WANTED_CLEAN":
                            saw_wanted = True
                        if name == "DT_PoliceAutomobile":
                            saw_dispatch = True
                for value in node.values():
                    walk(value, local)
            elif isinstance(node, list):
                for value in node:
                    walk(value, case_sensitive)

        files = sorted(DOCS.glob("*.json"))
        self.assertGreaterEqual(len(files), 2)
        for path in files:
            walk(json.loads(path.read_text(encoding="utf-8")), False)

        self.assertGreaterEqual(lower_hits, 40)
        self.assertGreaterEqual(exact_hits, 40)
        self.assertGreaterEqual(par_hits, 10)
        self.assertTrue(saw_wanted)
        self.assertTrue(saw_dispatch)
        self.assertTrue(saw_grenade)


class TestBuildResolve(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.mod = load_tool()

    def test_build_resolve_and_sections(self) -> None:
        mod = self.mod
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / "repo"
            extra = root / "extra"
            (repo / "docs" / "re-deep").mkdir(parents=True)
            (repo / "profiles").mkdir()
            (repo / "plugins" / "vise-menu" / "src").mkdir(parents=True)
            (repo / "docs" / "re-deep" / "names.json").write_text(
                json.dumps({"names": ["UniqueRepoTokenXYZ", "qcdiea", "qgeaaa"]}),
                encoding="utf-8",
            )
            (repo / "profiles" / "natives.1.0.2.1.json").write_text(
                json.dumps({"name": "NATIVE::UniqueNativeTokenXYZ"}),
                encoding="utf-8",
            )
            (repo / "plugins" / "vise-menu" / "src" / "weapon_catalog.hpp").write_text(
                "const char* k = \"UniqueHeaderTokenXYZ\";\n",
                encoding="utf-8",
            )
            (repo / "plugins" / "vise-menu" / "src" / "leonida_landmarks.hpp").write_text(
                "const char* region = \"UniqueLandmarkTokenXYZ\";\n",
                encoding="utf-8",
            )
            extra.mkdir()
            (extra / "Sample.cs").write_text(
                "class UniqueCsTokenXYZ { string Path = \"data/shop_items.meta\"; }\n",
                encoding="utf-8",
            )
            exe = root / "game.exe"
            exe.write_bytes(make_pe([
                (".text", b"ShouldNotHarvestToken\x00"),
                (".rdata", b"UniqueExeRdataToken\x00common:/data/handling.meta\x00"),
                (".data", b"UniqueExeDataToken\x00mods\\common\\data\\vehicles.meta\x00"),
            ]))
            out = root / "dict.json"
            built = run_tool([
                "build",
                "--out", str(out),
                "--exe", str(exe),
                "--repo", str(repo),
                "--extra-dir", str(extra),
            ])
            self.assertEqual(built.returncode, 0, built.stderr)
            self.assertTrue(out.is_file())
            payload = json.loads(out.read_text(encoding="utf-8"))
            self.assertEqual(set(payload), {"lower", "exact", "stats"})
            stats = payload["stats"]
            for key in (
                "tokens",
                "lower_entries",
                "exact_entries",
                "lower_collisions",
                "exact_collisions",
                "sources",
            ):
                self.assertIn(key, stats)
            self.assertGreater(stats["sources"]["exe_identifiers"], 0)
            self.assertGreater(stats["sources"]["repo_json"], 0)
            self.assertGreater(stats["sources"]["extra"], 0)
            self.assertGreater(stats["lower_collisions"], 0)
            self.assertGreater(stats["exact_collisions"], 0)

            def exact_has(name: str) -> bool:
                value = payload["exact"].get(f"{mod.joaat32_exact(name):08X}")
                if isinstance(value, str):
                    return value == name
                if isinstance(value, list):
                    return name in value
                return False

            for name in (
                "UniqueRepoTokenXYZ",
                "UniqueNativeTokenXYZ",
                "UniqueHeaderTokenXYZ",
                "UniqueLandmarkTokenXYZ",
                "UniqueCsTokenXYZ",
                "UniqueExeRdataToken",
                "UniqueExeDataToken",
                "WANTED_CLEAN",
                "EXP_TAG_GRENADE",
                "fMass",
                "fInitialDriveMaxFlatVel",
                "CHandlingData",
                "CWeaponInfo",
                "CWantedData",
                "CDispatchOrder",
                "WitnessInformation",
                "Flags",
                "common:/data/handling.meta",
                "handling.meta",
                "vehicles.meta",
                "qcdiea",
                "qgeaaa",
            ):
                self.assertTrue(exact_has(name), name)
            self.assertTrue(exact_has("NATIVE::UniqueNativeTokenXYZ"))
            self.assertFalse(exact_has("ShouldNotHarvestToken"))

            wanted = run_tool(["resolve", "--dict", str(out), "0xF9A85C87", "0x13DC33EC", "0x8A81EE87"])
            self.assertEqual(wanted.returncode, 0, wanted.stderr)
            lines = [line for line in wanted.stdout.splitlines() if line.startswith("0x")]
            self.assertEqual(len(lines), 3)
            _h, _lower, exact = line_fields(lines[0])
            self.assertEqual(_h, 0xF9A85C87)
            self.assertIn("WANTED_CLEAN", exact.split("|"))
            _h, _lower, exact = line_fields(lines[1])
            self.assertEqual(_h, 0x13DC33EC)
            self.assertIn("EXP_TAG_GRENADE", exact.split("|"))
            _h, lower, exact = line_fields(lines[2])
            self.assertEqual(_h, 0x8A81EE87)
            self.assertIn("exp_tag_grenade", lower.split("|"))
            self.assertIn("exp_tag_grenade", exact.split("|"))

            collision = run_tool(["resolve", "--dict", str(out), "0x914D1A69"])
            self.assertEqual(collision.returncode, 0, collision.stderr)
            _h, lower, exact = line_fields(collision.stdout)
            self.assertEqual(mod.joaat32_exact("qcdiea"), 0x914D1A69)
            self.assertEqual(mod.joaat32_exact("qgeaaa"), 0x914D1A69)
            for side in (lower, exact):
                parts = side.split("|")
                self.assertGreaterEqual(len(parts), 2)
                self.assertIn("qcdiea", parts)
                self.assertIn("qgeaaa", parts)
            stored = payload["exact"]["914D1A69"]
            self.assertIsInstance(stored, list)

            schema = root / "schema.json"
            schema.write_text(json.dumps({
                "name_hash": "0xF9A85C87",
                "rva": "0x05F41000",
                "note": "see 0xF9A85C87 in the proof",
                "members": [
                    {"hash": "0x13DC33EC"},
                    {"name_hash": 0x4B621302},
                ],
            }), encoding="utf-8")
            annotated = run_tool(["resolve", "--dict", str(out), str(schema)])
            self.assertEqual(annotated.returncode, 0, annotated.stderr)
            self.assertIn("hits=", annotated.stdout)
            data = json.loads(schema.read_text(encoding="utf-8"))
            self.assertEqual(data["name_hash"], "0xF9A85C87")
            self.assertIn("WANTED_CLEAN", _names(data["name_hash_resolved"]["exact"]))
            self.assertNotIn("rva_resolved", data)
            self.assertEqual(data["note"], "see 0xF9A85C87 in the proof")
            self.assertNotIn("note_resolved", data)
            self.assertIn("EXP_TAG_GRENADE", _names(data["members"][0]["hash_resolved"]["exact"]))
            self.assertIn("Flags", _names(data["members"][1]["name_hash_resolved"]["exact"]))
            first = schema.read_bytes()
            again = run_tool(["resolve", "--dict", str(out), str(schema)])
            self.assertEqual(again.returncode, 0, again.stderr)
            self.assertEqual(schema.read_bytes(), first)

            broken = root / "broken.exe"
            broken.write_bytes(b"MZ" + b"\x00" * 64)
            failed = run_tool(["build", "--out", str(root / "nope.json"), "--exe", str(broken)])
            self.assertEqual(failed.returncode, 1)
            self.assertIn("error:", failed.stderr)
            self.assertFalse((root / "nope.json").exists())

    def test_invalid_hex_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            out = root / "dict.json"
            built = run_tool(["build", "--out", str(out)])
            self.assertEqual(built.returncode, 0, built.stderr)
            schema = root / "schema.json"
            schema.write_text('{"hash": "0xF9A85C87"}\n', encoding="utf-8")
            before = schema.read_bytes()
            for bad in ("0x", "0xGG", "0xF9A85C8G", "0x123456789", "not-a-hash", "0x123456789ABC"):
                rejected = run_tool(["resolve", "--dict", str(out), bad, str(schema)])
                self.assertEqual(rejected.returncode, 2, bad)
                self.assertIn("invalid hex", rejected.stderr)
                self.assertEqual(schema.read_bytes(), before)
            missing = run_tool(["resolve", "--dict", str(root / "missing.json"), "0x1"])
            self.assertEqual(missing.returncode, 1)
            self.assertIn("error:", missing.stderr)
            usage = run_tool(["build"])
            self.assertEqual(usage.returncode, 2)

    def test_annotate_skips_non_hash_fields(self) -> None:
        mod = self.mod
        payload = {
            "lower": {},
            "exact": {"F9A85C87": "WANTED_CLEAN", "914D1A69": ["qcdiea", "qgeaaa"]},
            "stats": {},
        }
        node: dict[str, object] = {
            "hash": "0xF9A85C87",
            "other": "0xF9A85C87",
            "rva": "0xF9A85C87",
            "image_base": "0xF9A85C87",
            "enabled": True,
            "hash_miss": "0x01020304",
            "nested": [{"joaat32": "0x914D1A69"}],
        }
        hits = mod.annotate(node, payload)
        self.assertEqual(hits, 2)
        self.assertEqual(node["hash_resolved"], {"lower": None, "exact": "WANTED_CLEAN"})
        self.assertNotIn("other_resolved", node)
        self.assertNotIn("rva_resolved", node)
        self.assertNotIn("image_base_resolved", node)
        self.assertNotIn("hash_miss_resolved", node)
        self.assertIs(node["enabled"], True)
        nested = node["nested"]
        self.assertIsInstance(nested, list)
        assert isinstance(nested, list)
        self.assertEqual(nested[0]["joaat32_resolved"]["exact"], ["qcdiea", "qgeaaa"])
        again = mod.annotate(node, payload)
        self.assertEqual(again, 2)
        self.assertEqual(node["hash_resolved"]["exact"], "WANTED_CLEAN")


def _names(value: object) -> list[str]:
    if isinstance(value, str):
        return [value]
    if isinstance(value, list):
        return [item for item in value if isinstance(item, str)]
    return []


if __name__ == "__main__":
    unittest.main()
