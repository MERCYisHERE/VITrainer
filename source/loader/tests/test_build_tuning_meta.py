"""unittest coverage for tools/build_tuning_meta_from_extract.py."""

from __future__ import annotations

import ast
import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "build_tuning_meta_from_extract.py"
SITE_BUILDER = ROOT / "scripts" / "build-docs-site.py"

PROSE = "ZXQ-DIALOGUE-9f3c2a is copyrighted dialogue from the game files."
XML_BODY = "<Speech>ZXQ-DIALOGUE-9f3c2a hello partner from the cutscene</Speech>"
STOLEN_SUBTITLE = "Hello this is stolen subtitle text from the game files."

NAMES = [
    "CWantedTuning",
    "fMaxStars",
    "wantedFlags",
    "FLAG_A",
    "FLAG_B",
    "eWantedLevel",
    "WANTED_CLEAN",
    "WANTED_LEVEL1",
    "WANTED_LEVEL2",
    "wantedLevel",
    "fBonusStars",
    "CGraphicsConfig",
    "paramCount",
    "CWeaponLoadout",
    "ammoCount",
    "CHandlingData",
    "fInitialDriveMaxFlatVel",
    "dialogueLine",
    "CScenarioPoint",
    "CHeightmapTile",
    "CShopCatalog",
    "priceHash",
    "CDispatchTable",
    "dispatchCount",
]


def load_module(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


BUILDER = load_module(TOOL, "build_tuning_meta_from_extract")
SITE = load_module(SITE_BUILDER, "build_docs_site_tuning_meta")


def hx(name: str) -> str:
    return BUILDER.format_hash(BUILDER.joaat32(name))


class JoaatTests(unittest.TestCase):
    def test_known_vector_and_casefold(self) -> None:
        self.assertEqual(BUILDER.joaat32("player_jason"), 0x072B3FF4)
        self.assertEqual(BUILDER.joaat32("AbC"), BUILDER.joaat32("abc"))
        self.assertEqual(BUILDER.format_hash(0x072B3FF4), "0x072B3FF4")


class ClassifyTests(unittest.TestCase):
    def test_first_match_and_tokens(self) -> None:
        cases = {
            "WeaponPedShop": "weapons-combat",
            "VehicleWeapon": "weapons-combat",
            "CDispatchTable": "wanted-law",
            "law": "wanted-law",
            "Outlaw": "core-tuning",
            "CHandlingData": "vehicles-handling",
            "garage": "vehicles-handling",
            "PedWeather": "peds-ai",
            "common:/data/ai/conditionalanims": "peds-ai",
            "speed": "core-tuning",
            "CHeightmapTile": "world-weather",
            "common:/data/levels/americas/fallback_heightmap.dat": "world-weather",
            "water": "world-weather",
            "map": "ui-shops",
            "CShopCatalog": "ui-shops",
            "CGraphicsConfig": "core-tuning",
        }
        for text, domain in cases.items():
            self.assertEqual(BUILDER.classify_domain(text), domain, text)


class VfsTests(unittest.TestCase):
    def test_accepts_only_real_rage_paths(self) -> None:
        self.assertTrue(BUILDER.is_verified_vfs_path("common:/data/handling.meta"))
        self.assertTrue(BUILDER.is_verified_vfs_path("platform:/data/ui/shop.meta"))
        self.assertTrue(BUILDER.is_verified_vfs_path("commoncrc:/data/foo.meta"))
        self.assertTrue(BUILDER.is_verified_vfs_path("  common:/data/ai/conditionalanims  "))
        rejected = [
            "",
            "common:/",
            "common:",
            "http://example.com/handling.meta",
            "C:/Windows/handling.meta",
            "common:/data/../handling.meta",
            "common:\\data\\handling.meta",
            "common:/todo/file.meta",
            "common:/data//handling.meta",
            "not-a-path",
            "unknown",
        ]
        for path in rejected:
            self.assertFalse(BUILDER.is_verified_vfs_path(path), path)
        self.assertEqual(BUILDER.entry_kind_for_path("common:/data/handling.meta"), "file")
        self.assertEqual(BUILDER.entry_kind_for_path(""), "psin_schema")
        self.assertEqual(BUILDER.entry_kind_for_path("http://example.com/a.meta"), "psin_schema")


class BuildTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.override = _free_hash(0x11111111)
        cls.stolen = _free_hash(0x22222222, cls.override)
        cls.unresolved = _free_hash(0xABCDE012, cls.override, cls.stolen)
        cls.kept = _free_hash(0x1000, cls.override, cls.stolen, cls.unresolved)
        cls.docs = BUILDER.build_documents(
            _xml_doc(),
            _psin_doc(cls.override, cls.stolen, cls.unresolved, cls.kept),
            _dict_doc(cls.override, cls.stolen),
            _vfs_doc(),
        )

    def test_domains_and_determinism(self) -> None:
        self.assertEqual(
            list(self.docs),
            [
                "wanted-law",
                "vehicles-handling",
                "weapons-combat",
                "peds-ai",
                "world-weather",
                "ui-shops",
                "core-tuning",
            ],
        )
        again = BUILDER.build_documents(
            _xml_doc(),
            _psin_doc(self.override, self.stolen, self.unresolved, self.kept),
            _dict_doc(self.override, self.stolen),
            _vfs_doc(),
        )
        self.assertEqual(again, self.docs)

    def test_joaat_resolution_and_explicit_override(self) -> None:
        wanted = _struct(self.docs, "CWantedTuning")
        self.assertEqual(wanted["vi_hash"], hx("CWantedTuning"))
        names = [field["name"] for field in wanted["fields"]]
        self.assertIn("fMaxStars", names)
        self.assertIn("CustomFlagName", names)
        custom = _field(wanted, "CustomFlagName")
        self.assertIn(BUILDER.format_hash(self.override), custom["description"])
        self.assertTrue(custom["verified"])
        self.assertNotEqual(BUILDER.joaat32("CustomFlagName"), self.override)

    def test_low_member_hash_dropped_and_boundary_kept(self) -> None:
        blob = json.dumps(self.docs)
        self.assertNotIn("SHOULD_DROP", blob)
        wanted = _struct(self.docs, "CWantedTuning")
        kept = [field for field in wanted["fields"] if "Offset 0x14." in field["description"]]
        self.assertEqual(len(kept), 1)
        self.assertEqual(kept[0]["name"], "KEPT_EDGE")
        self.assertTrue(kept[0]["verified"])
        self.assertIn("0x00001000", kept[0]["description"])

    def test_dedup_merges_fields_bits_and_enums(self) -> None:
        structs = [struct for _file in _files(self.docs) for struct in _file["structs"]]
        matches = [struct for struct in structs if struct["name"] == "CWantedTuning"]
        self.assertEqual(len(matches), 1)
        wanted = matches[0]
        names = [field["name"] for field in wanted["fields"]]
        self.assertEqual(names.count("fMaxStars"), 1)
        self.assertIn("fBonusStars", names)
        flags = _field(wanted, "wantedFlags")
        self.assertEqual(flags["type"], "bitset")
        self.assertEqual([bit["bit"] for bit in flags["bits"]], [0, 1])
        self.assertEqual(flags["bits"][0]["name"], "FLAG_A")
        self.assertEqual(flags["bits"][1]["name"], "FLAG_B")
        self.assertEqual(flags["bits"][0]["mask"], "0x00000001")
        self.assertTrue(flags["verified"])
        enum = _struct(self.docs, "eWantedLevel")
        self.assertEqual(enum["vi_type"], "parEnum")
        self.assertEqual(
            [(field["name"], field["default_hint"]) for field in enum["fields"]],
            [("WANTED_CLEAN", "0"), ("WANTED_LEVEL1", "1"), ("WANTED_LEVEL2", "2")],
        )
        self.assertTrue(all(field["verified"] is True for field in enum["fields"]))
        self.assertIn("struct_hash=" + hx("CWantedTuning"), wanted["summary"])
        self.assertIn("byte_size=88", wanted["summary"])

    def test_copyright_safe_stripping(self) -> None:
        blob = json.dumps(self.docs)
        self.assertNotIn(PROSE, blob)
        self.assertNotIn("ZXQ-DIALOGUE-9f3c2a", blob)
        self.assertNotIn(XML_BODY, blob)
        self.assertNotIn("<Speech>", blob)
        self.assertNotIn(STOLEN_SUBTITLE, blob)
        self.assertNotIn("not-a-path", blob)
        self.assertNotIn("http://example.com/wanted.meta", blob)
        self.assertNotIn("C:/Windows/handling.meta", blob)
        self.assertNotIn("common:/todo/file.meta", blob)
        dialogue = _field(_struct(self.docs, "CHandlingData"), "dialogueLine")
        self.assertEqual(dialogue["type"], "string")
        self.assertNotIn("default_hint", dialogue)
        self.assertNotIn("ZXQ", dialogue["description"])
        self.assertEqual(dialogue["patch_example"]["text"], "{{value}}")

    def test_vfs_kind_and_patch_targets(self) -> None:
        handling = _file_with_struct(self.docs, "CHandlingData")
        self.assertEqual(handling["vfs_path"], "common:/data/handling.meta")
        self.assertEqual(handling["format"], "meta")
        self.assertEqual(handling["status"], "verified")
        self.assertIn("entry_kind=file", handling["source_notes"])
        self.assertTrue(handling["source_notes"].index("entry_kind=file") == 0)
        flat = _field(_struct(self.docs, "CHandlingData"), "fInitialDriveMaxFlatVel")
        self.assertEqual(flat["patch_example"]["op"], "set_attr")
        self.assertEqual(flat["patch_example"]["xpath"], "HandlingData/Item/fInitialDriveMaxFlatVel")
        self.assertEqual(flat["default_hint"], "145")
        self.assertEqual(flat["range_hint"], "[0, 200]")
        self.assertTrue(flat["verified"])

        wanted_file = _file_with_struct(self.docs, "CWantedTuning")
        self.assertEqual(wanted_file["vfs_path"], "")
        self.assertEqual(wanted_file["entry_kind"], "decoded_schema")
        self.assertEqual(wanted_file["format"], "meta")
        self.assertEqual(wanted_file["status"], "partial")
        self.assertIn("entry_kind=psin_schema", wanted_file["source_notes"])
        self.assertIn("rpf_source=data.rpf", wanted_file["source_notes"])
        self.assertIn("struct_hash=" + hx("CWantedTuning"), wanted_file["source_notes"])
        self.assertNotIn("patch_example", json.dumps(wanted_file))
        self.assertNotIn('"target"', json.dumps(wanted_file))

        weapon = _file_with_struct(self.docs, "CWeaponLoadout")
        self.assertEqual(weapon["vfs_path"], "platform:/data/ai/weapons/loadout.meta")
        self.assertEqual(self.docs["weapons-combat"]["domain"], "weapons-combat")
        self.assertIn("entry_kind=file", weapon["source_notes"])
        self.assertIn("patch_example", json.dumps(weapon))

        self.assertEqual(
            _file_with_struct(self.docs, "CScenarioPoint")["vfs_path"],
            "common:/data/ai/conditionalanims",
        )
        self.assertIn("peds-ai", self.docs)
        height = _file_with_struct(self.docs, "CHeightmapTile")
        self.assertEqual(height["format"], "meta")
        self.assertIn("world-weather", self.docs)
        self.assertIn(".dat", height["summary"])
        self.assertEqual(
            _file_with_struct(self.docs, "CShopCatalog")["vfs_path"],
            "platform:/data/ui/shop.meta",
        )
        self.assertIn("core-tuning", self.docs)
        core = _file_with_struct(self.docs, "CGraphicsConfig")
        self.assertEqual(core["vfs_path"], "")
        self.assertIn("entry_kind=psin_schema", core["source_notes"])

        for file_doc in _files(self.docs):
            path = file_doc["vfs_path"]
            self.assertTrue(path == "" or BUILDER.is_verified_vfs_path(path))
            if path == "":
                self.assertNotIn("patch_example", json.dumps(file_doc))
                self.assertIn("entry_kind=psin_schema", file_doc["source_notes"])
            else:
                self.assertIn("entry_kind=file", file_doc["source_notes"])

    def test_schema_documents_pass_portal_validator(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            written = BUILDER.write_documents(self.docs, out)
            self.assertEqual(
                sorted(path.name for path in written),
                sorted(f"{domain}.json" for domain in self.docs),
            )
            loaded = SITE.load_tuning_meta_documents(out)
        self.assertEqual([doc["domain"] for doc in loaded], sorted(self.docs))
        self.assertTrue(all(doc["schema"] == "vise.tuning_meta.v1" for doc in loaded))

    def test_unresolved_only_blob_is_needs_decode(self) -> None:
        docs = BUILDER.build_documents(
            None,
            {
                "blobs": [
                    {
                        "rpf": "data.rpf",
                        "offset": "0x10",
                        "structs": [
                            {
                                "hash": "0x0A11F001",
                                "byte_size": 4,
                                "members": [
                                    {"hash": "0x0A11F002", "type": "int", "offset": 0},
                                ],
                            }
                        ],
                    }
                ]
            },
            None,
            None,
        )
        self.assertEqual(list(docs), ["core-tuning"])
        file_doc = docs["core-tuning"]["files"][0]
        self.assertEqual(file_doc["status"], "needs_decode")
        self.assertEqual(file_doc["vfs_path"], "")
        field = file_doc["structs"][0]["fields"][0]
        self.assertEqual(field["name"], "UNRESOLVED_0A11F002")
        self.assertFalse(field["verified"])
        self.assertNotIn("patch_example", field)

    def test_empty_extract_writes_nothing(self) -> None:
        docs = BUILDER.build_documents({"files": []}, {"blobs": []}, None, None)
        self.assertEqual(docs, {})

    def test_stdlib_only(self) -> None:
        tree = ast.parse(TOOL.read_text(encoding="utf-8"))
        modules = set()
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                modules.update(alias.name.split(".")[0] for alias in node.names)
            elif isinstance(node, ast.ImportFrom) and node.module:
                modules.add(node.module.split(".")[0])
        self.assertLessEqual(
            modules,
            {"__future__", "argparse", "json", "re", "sys", "dataclasses", "pathlib", "typing"},
        )


class CliTests(unittest.TestCase):
    def test_cli_writes_domain_file(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            psin = root / "psin.json"
            out = root / "out"
            psin.write_text(
                json.dumps(
                    {
                        "blobs": [
                            {
                                "rpf": "data.rpf",
                                "offset": "0x10",
                                "structs": [
                                    {
                                        "hash": "0x0A11F001",
                                        "byte_size": 4,
                                        "members": [
                                            {"hash": "0x0A11F002", "type": "int", "offset": 0},
                                        ],
                                    }
                                ],
                            }
                        ]
                    }
                ),
                encoding="utf-8",
            )
            result = subprocess.run(
                [sys.executable, str(TOOL), "--psin-schemas", str(psin), "--out-dir", str(out)],
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("core-tuning.json", result.stdout)
            self.assertTrue((out / "core-tuning.json").is_file())
            self.assertFalse((out / "wanted-law.json").exists())

    def test_cli_rejects_missing_input(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out"
            missing = Path(tmp) / "missing.json"
            result = subprocess.run(
                [sys.executable, str(TOOL), "--xml-schemas", str(missing), "--out-dir", str(out)],
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
            )
            self.assertEqual(result.returncode, 2)
            self.assertIn("error:", result.stderr)

            bad = Path(tmp) / "bad.json"
            bad.write_text("{", encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(TOOL), "--xml-schemas", str(bad), "--out-dir", str(out)],
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
            )
            self.assertEqual(result.returncode, 2)

            result = subprocess.run(
                [sys.executable, str(TOOL), "--out-dir", str(out)],
                cwd=ROOT,
                capture_output=True,
                text=True,
                encoding="utf-8",
            )
            self.assertEqual(result.returncode, 2)


def _free_hash(seed: int, *blocked: int) -> int:
    taken = {BUILDER.joaat32(name) for name in NAMES}
    taken.add(BUILDER.joaat32("CustomFlagName"))
    taken.update(blocked)
    candidate = seed & 0xFFFFFFFF
    while candidate in taken:
        candidate = (candidate + 1) & 0xFFFFFFFF
    return candidate


def _dict_doc(override: int, stolen: int) -> dict:
    return {
        "names": NAMES,
        BUILDER.format_hash(override): "CustomFlagName",
        BUILDER.format_hash(stolen): STOLEN_SUBTITLE,
    }


def _vfs_doc() -> dict:
    return {
        hx("CWantedTuning"): "http://example.com/wanted.meta",
        hx("CWeaponLoadout"): "platform:/data/ai/weapons/loadout.meta",
        "CGraphicsConfig": "C:/Windows/handling.meta",
        "data.rpf+0x30000": "common:/todo/file.meta",
    }


def _xml_doc() -> dict:
    return {
        "files": [
            {
                "vfs_path": "common:/data/handling.meta",
                "format": "meta",
                "xml": XML_BODY,
                "structs": [
                    {
                        "name": "CHandlingData",
                        "xpath_root": "HandlingData/Item",
                        "fields": [
                            {
                                "name": "fInitialDriveMaxFlatVel",
                                "type": "float",
                                "attr": "value",
                                "offset": 0x9C,
                                "default": 145,
                                "min": 0,
                                "max": 200,
                            },
                            {
                                "name": "dialogueLine",
                                "type": "string",
                                "text": PROSE,
                                "description": PROSE,
                            },
                        ],
                    }
                ],
            },
            {
                "vfs_path": "common:/data/ai/conditionalanims",
                "format": "meta",
                "structs": [
                    {
                        "name": "CScenarioPoint",
                        "fields": [{"name": "slotCount", "type": "int", "offset": 0}],
                    }
                ],
            },
            {
                "vfs_path": "common:/data/levels/americas/fallback_heightmap.dat",
                "structs": [
                    {
                        "name": "CHeightmapTile",
                        "fields": [{"name": "cellSize", "type": "float", "offset": 0}],
                    }
                ],
            },
            {
                "vfs_path": "platform:/data/ui/shop.meta",
                "structs": [
                    {
                        "name": "CShopCatalog",
                        "fields": [{"name": "priceHash", "type": "hash", "offset": 0}],
                    }
                ],
            },
            {
                "vfs_path": "not-a-path",
                "structs": [
                    {
                        "name": "CDispatchTable",
                        "fields": [{"name": "dispatchCount", "type": "int", "offset": 0}],
                    }
                ],
            },
            {
                "vfs_path": "common:/data/handling.meta",
                "structs": [
                    {
                        "name": "Hello there partner welcome to the city",
                        "fields": [{"name": "x", "type": "int"}],
                    }
                ],
            },
        ]
    }


def _psin_doc(override: int, stolen: int, unresolved: int, kept: int) -> dict:
    return {
        "blobs": [
            {
                "rpf": "data.rpf",
                "offset": "0x13000",
                "structs": [
                    {
                        "hash": hx("CWantedTuning"),
                        "byte_size": 88,
                        "members": [
                            {"hash": hx("fMaxStars"), "offset": 4, "runtime_type": "0x21"},
                            {
                                "hash": hx("wantedFlags"),
                                "offset": 8,
                                "runtime_type": "0x65",
                                "bits": [{"bit": 0, "mask": "0x1", "hash": hx("FLAG_A")}],
                            },
                            {"hash": "0x20", "name": "SHOULD_DROP", "type": "int", "offset": 0},
                            {"hash": BUILDER.format_hash(kept), "name": "KEPT_EDGE", "type": "int", "offset": 20},
                            {"hash": BUILDER.format_hash(unresolved), "offset": 12, "type": "float"},
                            {"hash": BUILDER.format_hash(override), "offset": 16, "type": "int"},
                            {
                                "hash": BUILDER.format_hash(stolen),
                                "offset": 24,
                                "type": "int",
                                "text": STOLEN_SUBTITLE,
                            },
                            {
                                "hash": hx("wantedLevel"),
                                "offset": 28,
                                "runtime_type": "0x62",
                                "extra": hx("eWantedLevel"),
                            },
                        ],
                    }
                ],
                "enums": [
                    {
                        "hash": hx("eWantedLevel"),
                        "values": [
                            {"value": 0, "hash": hx("WANTED_CLEAN")},
                            {"value": 1, "hash": hx("WANTED_LEVEL1"), "text": PROSE},
                        ],
                    }
                ],
            },
            {
                "rpf": "data.rpf",
                "offset": "0x20000",
                "structs": [
                    {
                        "hash": hx("CWantedTuning"),
                        "byte_size": 88,
                        "members": [
                            {
                                "hash": hx("wantedFlags"),
                                "offset": 8,
                                "type": "bitset",
                                "bits": [
                                    {"bit": 0, "mask": "0x1", "hash": hx("FLAG_A")},
                                    {"bit": 1, "mask": "0x2", "hash": hx("FLAG_B")},
                                ],
                            },
                            {"hash": hx("fBonusStars"), "offset": 32, "type": "int"},
                        ],
                    }
                ],
                "enums": [
                    {
                        "hash": hx("eWantedLevel"),
                        "values": [
                            {"value": 1, "hash": hx("WANTED_LEVEL1")},
                            {"value": 2, "hash": hx("WANTED_LEVEL2")},
                        ],
                    }
                ],
            },
            {
                "rpf": "data.rpf",
                "offset": "0x30000",
                "structs": [
                    {
                        "hash": hx("CGraphicsConfig"),
                        "byte_size": 16,
                        "members": [{"hash": hx("paramCount"), "offset": 0, "type": "int"}],
                    }
                ],
            },
            {
                "rpf": "data.rpf",
                "offset": "0x40000",
                "structs": [
                    {
                        "hash": hx("CWeaponLoadout"),
                        "byte_size": 32,
                        "members": [{"hash": hx("ammoCount"), "offset": 0, "type": "int"}],
                    }
                ],
            },
        ]
    }


def _files(docs: dict) -> list[dict]:
    found = []
    for doc in docs.values():
        found.extend(doc["files"])
    return found


def _struct(docs: dict, name: str) -> dict:
    for file_doc in _files(docs):
        for struct in file_doc["structs"]:
            if struct["name"] == name:
                return struct
    raise AssertionError(name)


def _file_with_struct(docs: dict, name: str) -> dict:
    for file_doc in _files(docs):
        if any(struct["name"] == name for struct in file_doc["structs"]):
            return file_doc
    raise AssertionError(name)


def _field(struct: dict, name: str) -> dict:
    for field in struct["fields"]:
        if field["name"] == name:
            return field
    raise AssertionError(name)


if __name__ == "__main__":
    unittest.main()
