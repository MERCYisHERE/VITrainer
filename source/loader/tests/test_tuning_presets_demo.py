"""The tuning-presets demo pack stays on verified 1.0.2.1 names and real files."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
PACK = ROOT / "examples" / "tuning-presets-demo"
TOOL = ROOT / "tools" / "vpatch_check.py"

SCHEMA_PRESET = "vise.xml_preset.v1"
SCHEMA_PATCH = "vise.xml_patch.v1"

ALLOWED_TAGS = {
    "WitnessInformation",
    "NumWitnesses",
    "Flags",
    "CDispatchResponse",
    "MinWantedLevel",
    "MaxWantedLevel",
    "CDispatchData",
    "WantedResponse",
    "CHandlingData",
    "fInitialDriveMaxFlatVel",
    "fSteeringLock",
    "fLowSpeedTractionLossMult",
    "fHandBrakeForce",
    "fBrakeForce",
    "CarHandlingData",
    "_0x9A0555C4",
    "_0x76AB666B",
    "_0x8C8B3502",
}

FORBIDDEN = (
    "fInitialDriveForce",
    "fTractionCurveMax",
    "handlingName",
    "COQUETTE",
    "CHandlingDataMgr",
    "CWanted",
    "type=WITNESS",
    "0x01000000",
    "0x02000000",
)

WANTED_TEXT = {
    "0",
    "1",
    "2",
    "4",
    "6",
    "WANTED_CLEAN",
    "WANTED_LEVEL1",
    "WANTED_LEVEL2",
    "WANTED_LEVEL6",
}

WANTED_XML = """\
<WitnessInformation>
  <Flags>1</Flags>
  <NumWitnesses>2</NumWitnesses>
</WitnessInformation>
<CDispatchData>
  <WantedResponse>WANTED_LEVEL3</WantedResponse>
</CDispatchData>
<CDispatchResponse>
  <MinWantedLevel>3</MinWantedLevel>
  <MaxWantedLevel>5</MaxWantedLevel>
</CDispatchResponse>
"""

HANDLING_XML = """\
<CHandlingData>
  <fInitialDriveMaxFlatVel value="40.0" />
</CHandlingData>
<fSteeringLock value="40" />
<fLowSpeedTractionLossMult value="1" />
<fHandBrakeForce value="0.8" />
<fBrakeForce value="1" />
<CarHandlingData>
  <_0x9A0555C4 value="1" />
  <_0x76AB666B value="2" />
  <_0x8C8B3502 value="1" />
</CarHandlingData>
"""


def run_tool(args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, str(TOOL), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )


def is_slug(text: str) -> bool:
    if not text or len(text) > 64:
        return False
    first = text[0]
    if not (("a" <= first <= "z") or ("0" <= first <= "9")):
        return False
    for ch in text:
        if not (("a" <= ch <= "z") or ("0" <= ch <= "9") or ch in "-_"):
            return False
    return True


def has_control(text: str) -> bool:
    return any(ord(ch) < 0x20 or ord(ch) == 0x7F for ch in text)


class TuningPresetsDemoTests(unittest.TestCase):
    def test_pack_files_and_checker(self) -> None:
        presets = sorted(PACK.rglob("preset.json"))
        patches = sorted(PACK.rglob("*.vpatch.json"))
        self.assertEqual(
            [path.relative_to(PACK).as_posix() for path in presets],
            [
                "arcade-drift/preset.json",
                "hardcore-police/preset.json",
                "stealth-witness/preset.json",
            ],
        )
        self.assertEqual(
            [path.relative_to(PACK).as_posix() for path in patches],
            [
                "arcade-drift/handling.vpatch.json",
                "hardcore-police/police.vpatch.json",
                "stealth-witness/witness.vpatch.json",
            ],
        )

        result = run_tool(["validate", "examples/tuning-presets-demo"])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("ok examples/tuning-presets-demo/arcade-drift/handling.vpatch.json", result.stdout)
        self.assertIn("ok examples/tuning-presets-demo/hardcore-police/police.vpatch.json", result.stdout)
        self.assertIn("ok examples/tuning-presets-demo/stealth-witness/witness.vpatch.json", result.stdout)
        self.assertIn("3 file(s), 0 error(s)", result.stdout)

        conflicts = run_tool(["conflicts", "examples/tuning-presets-demo"])
        self.assertEqual(conflicts.returncode, 0, conflicts.stdout + conflicts.stderr)
        self.assertIn("conflicts: 6", conflicts.stdout)
        self.assertIn(
            "conflict: stealth-witness vs hardcore-police field #text path WitnessInformation/NumWitnesses (set_text)",
            conflicts.stdout,
        )
        self.assertIn(
            "conflict: stealth-witness vs hardcore-police field #text path WitnessInformation/Flags (bitset overlap)",
            conflicts.stdout,
        )
        self.assertNotIn("arcade-drift", conflicts.stdout)

        for path in PACK.rglob("*.json"):
            text = path.read_text(encoding="utf-8")
            for banned in FORBIDDEN:
                self.assertNotIn(banned, text, f"{banned} in {path.name}")

    def test_presets_reference_real_patches(self) -> None:
        manifests: dict[str, dict] = {}
        referenced: set[Path] = set()
        for path in sorted(PACK.rglob("preset.json")):
            body = json.loads(path.read_text(encoding="utf-8"))
            self.assertIsInstance(body, dict)
            self.assertEqual(set(body), self._allowed_keys(path.parent.name))
            self.assertEqual(body["schema"], SCHEMA_PRESET)
            self.assertEqual(body["id"], path.parent.name)
            self.assertTrue(is_slug(body["id"]))
            self.assertIsInstance(body["title"], str)
            self.assertTrue(body["title"])
            self.assertLessEqual(len(body["title"]), 255)
            self.assertFalse(has_control(body["title"]))
            self.assertIsInstance(body["description"], str)
            self.assertLessEqual(len(body["description"]), 1024)
            self.assertFalse(has_control(body["description"]))
            self.assertIsInstance(body["default_enabled"], bool)
            self.assertIsInstance(body["patches"], list)
            self.assertEqual(len(body["patches"]), 1)
            self.assertEqual(len(set(body["patches"])), len(body["patches"]))
            for name in body["patches"]:
                self.assertIsInstance(name, str)
                self.assertTrue(name.endswith(".vpatch.json"))
                self.assertNotIn("/", name)
                self.assertNotIn("\\", name)
                patch_path = path.parent / name
                self.assertTrue(patch_path.is_file(), patch_path)
                referenced.add(patch_path.resolve())
                patch = json.loads(patch_path.read_text(encoding="utf-8"))
                self.assertEqual(patch["schema"], SCHEMA_PATCH)
                self.assertEqual(patch["mod"], body["id"])
            manifests[body["id"]] = body

        on_disk = {path.resolve() for path in PACK.rglob("*.vpatch.json")}
        self.assertEqual(referenced, on_disk)

        self.assertEqual(manifests["stealth-witness"]["default_enabled"], True)
        self.assertEqual(manifests["hardcore-police"]["default_enabled"], False)
        self.assertEqual(manifests["arcade-drift"]["default_enabled"], False)
        self.assertEqual(manifests["stealth-witness"]["group"], "wanted-witness")
        self.assertEqual(manifests["hardcore-police"]["group"], "wanted-witness")
        self.assertNotIn("group", manifests["arcade-drift"])
        self.assertEqual(manifests["stealth-witness"]["conflicts_with"], ["hardcore-police"])
        self.assertEqual(manifests["hardcore-police"]["conflicts_with"], ["stealth-witness"])
        self.assertNotIn("conflicts_with", manifests["arcade-drift"])
        for preset_id, body in manifests.items():
            for other in body.get("conflicts_with", []):
                self.assertIn(other, manifests)
                self.assertNotEqual(other, preset_id)
                self.assertIn(preset_id, manifests[other]["conflicts_with"])

    def test_patch_selectors_are_verified_names(self) -> None:
        for path in PACK.rglob("*.vpatch.json"):
            patch = json.loads(path.read_text(encoding="utf-8"))
            self.assertEqual(patch["schema"], SCHEMA_PATCH)
            self.assertIsInstance(patch["target"], str)
            self.assertIn(":/", patch["target"])
            self.assertNotIn("..", patch["target"])
            for op in patch["ops"]:
                for segment in op["path"].split("/"):
                    tag = segment.split("[", 1)[0]
                    self.assertIn(tag, ALLOWED_TAGS, f"{tag} in {path.name}")
                if op["op"] == "set_text":
                    self.assertIn(op["value"], WANTED_TEXT)
                if op["op"] in ("bitset_set", "bitset_clear"):
                    self.assertIn(op["mask"], ("0x01", "0x02"))
                    self.assertNotIn("attr", op)

    def test_preview_each_preset_folder(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            wanted = root / "wanted.meta"
            handling = root / "handling.meta"
            wanted.write_text(WANTED_XML, encoding="utf-8", newline="\n")
            handling.write_text(HANDLING_XML, encoding="utf-8", newline="\n")

            quiet = run_tool(["preview", "--base", str(wanted), "examples/tuning-presets-demo/stealth-witness"])
            self.assertEqual(quiet.returncode, 0, quiet.stdout + quiet.stderr)
            self.assertIn("+  <Flags>0</Flags>", quiet.stdout)
            self.assertIn("+  <NumWitnesses>0</NumWitnesses>", quiet.stdout)
            self.assertIn("+  <WantedResponse>WANTED_CLEAN</WantedResponse>", quiet.stdout)
            self.assertIn("+  <MinWantedLevel>0</MinWantedLevel>", quiet.stdout)
            self.assertIn("+  <MaxWantedLevel>1</MaxWantedLevel>", quiet.stdout)

            heat = run_tool(["preview", "--base", str(wanted), "examples/tuning-presets-demo/hardcore-police"])
            self.assertEqual(heat.returncode, 0, heat.stdout + heat.stderr)
            self.assertIn("+  <Flags>3</Flags>", heat.stdout)
            self.assertIn("+  <NumWitnesses>4</NumWitnesses>", heat.stdout)
            self.assertIn("+  <WantedResponse>WANTED_LEVEL6</WantedResponse>", heat.stdout)
            self.assertIn("+  <MinWantedLevel>2</MinWantedLevel>", heat.stdout)
            self.assertIn("+  <MaxWantedLevel>6</MaxWantedLevel>", heat.stdout)

            drift = run_tool(["preview", "--base", str(handling), "examples/tuning-presets-demo/arcade-drift"])
            self.assertEqual(drift.returncode, 0, drift.stdout + drift.stderr)
            self.assertIn('+  <fInitialDriveMaxFlatVel value="46" />', drift.stdout)
            self.assertIn('+<fSteeringLock value="54" />', drift.stdout)
            self.assertIn('+<fLowSpeedTractionLossMult value="1.5" />', drift.stdout)
            self.assertIn('+<fHandBrakeForce value="1" />', drift.stdout)
            self.assertIn('+<fBrakeForce value="0.85" />', drift.stdout)
            self.assertIn('+  <_0x9A0555C4 value="1.1" />', drift.stdout)
            self.assertIn('+  <_0x76AB666B value="1.7" />', drift.stdout)
            self.assertIn('+  <_0x8C8B3502 value="1.1" />', drift.stdout)

    def _allowed_keys(self, folder: str) -> set[str]:
        keys = {"schema", "id", "title", "description", "default_enabled", "patches"}
        if folder != "arcade-drift":
            keys.update({"group", "conflicts_with"})
        return keys


if __name__ == "__main__":
    unittest.main()
