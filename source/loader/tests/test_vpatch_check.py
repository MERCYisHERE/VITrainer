"""unittest coverage for tools/vpatch_check.py."""

from __future__ import annotations

import importlib.util
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
TOOL = ROOT / "tools" / "vpatch_check.py"

HANDLING_XML = """\
<CHandlingDataMgr>
  <HandlingData>
    <Item type="CHandlingData">
      <handlingName>COQUETTE2</handlingName>
      <fInitialDriveForce value="0.10" />
    </Item>
    <Item type="CHandlingData">
      <handlingName>COQUETTE</handlingName>
      <fInitialDriveForce value="0.25" />
      <fInitialDriveMaxFlatVel value="145.0" />
      <fTractionCurveMax value="2.0" />
    </Item>
  </HandlingData>
</CHandlingDataMgr>
"""

DLC_XML = """\
<SMandatoryPacksData>
  <Paths>
    <Item>dlcpacks:/keep/</Item>
  </Paths>
</SMandatoryPacksData>
"""

WITNESS_XML = """\
<WitnessInformation>
  <Flags hex="1">0B000000</Flags>
  <Item type="WITNESS" enabled="true" />
</WitnessInformation>
"""


def load_tool():
    spec = importlib.util.spec_from_file_location("vpatch_check", TOOL)
    if spec is None or spec.loader is None:
        raise RuntimeError("cannot load vpatch_check")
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
    )


def write_patch(directory: Path, name: str, body: dict) -> Path:
    path = directory / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(body), encoding="utf-8", newline="\n")
    return path


def patch(mod: str, priority: int, target: str, ops: list, **extra) -> dict:
    body = {
        "schema": "vise.xml_patch.v1",
        "mod": mod,
        "priority": priority,
        "target": target,
        "ops": ops,
    }
    body.update(extra)
    return body


class VpatchCheckTests(unittest.TestCase):
    def test_examples_validate(self) -> None:
        result = run_tool(["validate", "examples/xml-patch-demo"])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("ok examples/xml-patch-demo/mods/patches/handling-tuner/coquette_sport.vpatch.json", result.stdout)
        self.assertIn("ok examples/xml-patch-demo/mods/patches/dlc-pack-demo/register_pack.vpatch.json", result.stdout)
        self.assertIn("ok examples/xml-patch-demo/mods/patches/witness-tuning/witness_flags.vpatch.json", result.stdout)
        self.assertIn("3 file(s), 0 error(s)", result.stdout)

    def test_examples_conflicts_clean(self) -> None:
        result = run_tool(["conflicts", "examples/xml-patch-demo"])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("conflicts: 0", result.stdout)
        self.assertNotIn("conflict:", result.stdout)

    def test_malformed_json(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "broken.vpatch.json"
            path.write_text("{", encoding="utf-8")
            result = run_tool(["validate", str(path)])
            self.assertEqual(result.returncode, 1)
            self.assertIn("JSON", result.stdout)
            conflicts = run_tool(["conflicts", tmp])
            self.assertEqual(conflicts.returncode, 1)
            self.assertIn("JSON", conflicts.stdout)

    def test_wrong_schema(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "bad.vpatch.json",
                {
                    "schema": "vise.xml_patch.v0",
                    "mod": "m",
                    "priority": 1,
                    "target": "common:/data/a.xml",
                    "ops": [],
                },
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("schema must be vise.xml_patch.v1", result.stdout)

    def test_target_traversal(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "escape.vpatch.json",
                patch("m", 1, "common:/data/../secret.xml", []),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("target rejected by virtual path rules", result.stdout)

    def test_bad_mount_and_control_char(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_patch(root, "mount.vpatch.json", patch("m", 1, "bad mount:/file.xml", []))
            write_patch(root, "ctrl.vpatch.json", patch("m", 1, "common:/data/a\u0001b.xml", []))
            write_patch(root, "dots.vpatch.json", patch("m", 1, "..:/secret.xml", []))
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertEqual(result.stdout.count("target rejected by virtual path rules"), 3)

    def test_nan_factor(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "nan.vpatch.json"
            path.write_text(
                '{"schema":"vise.xml_patch.v1","mod":"m","priority":1,'
                '"target":"common:/data/a.xml","ops":[{"op":"scale_attr",'
                '"path":"Root/A","attr":"value","factor":NaN}]}',
                encoding="utf-8",
            )
            result = run_tool(["validate", str(path)])
            self.assertEqual(result.returncode, 1)
            self.assertIn("finite", result.stdout)

    def test_min_exceeds_max(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "bounds.vpatch.json",
                patch(
                    "m",
                    1,
                    "common:/data/a.xml",
                    [
                        {
                            "op": "add_attr",
                            "path": "Root/A",
                            "attr": "value",
                            "delta": 1.0,
                            "min": 5,
                            "max": 1,
                        }
                    ],
                ),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("min exceeds max", result.stdout)

    def test_invalid_op(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "op.vpatch.json",
                patch("m", 1, "common:/data/a.xml", [{"op": "explode", "path": "Root/A"}]),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("unknown op 'explode'", result.stdout)

    def test_bad_xml_fragment(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_patch(
                root,
                "append.vpatch.json",
                patch(
                    "m",
                    1,
                    "common:/data/a.xml",
                    [{"op": "append_child", "path": "Root", "xml": "<Item>"}],
                ),
            )
            write_patch(
                root,
                "upsert.vpatch.json",
                patch(
                    "m",
                    1,
                    "common:/data/a.xml",
                    [
                        {
                            "op": "upsert_item",
                            "path": "Root",
                            "match_child": "handlingName",
                            "match_value": "CAR",
                            "xml": "<Item></Item><Item></Item>",
                        }
                    ],
                ),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("XML", result.stdout)
            self.assertGreaterEqual(result.stdout.count("XML"), 2)

    def test_bad_bitset_mask(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "mask.vpatch.json",
                patch(
                    "m",
                    1,
                    "common:/data/a.xml",
                    [{"op": "bitset_set", "path": "Root/Flags", "mask": "0xGG"}],
                ),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("bad bitset mask", result.stdout)

    def test_leading_slash_selector_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "slash.vpatch.json",
                patch(
                    "m",
                    1,
                    "common:/data/a.xml",
                    [{"op": "set_text", "path": "/Root/Name", "value": "x"}],
                ),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("empty selector segment", result.stdout)

    def test_unknown_fields_ignored(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            write_patch(
                Path(tmp),
                "extra.vpatch.json",
                patch(
                    "m",
                    0,
                    "common:/data/tune/wanted.meta",
                    [],
                    id="quiet-witnesses",
                    enabled=False,
                    preset={"label": "Quiet witnesses", "default_on": True},
                ),
            )
            result = run_tool(["validate", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_destructive_conflict(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "common:/data/handling.meta"
            path = "CHandlingDataMgr/HandlingData/Item[handlingName=COQUETTE]/fMass"
            write_patch(
                root / "early",
                "a.vpatch.json",
                patch("alpha-tune", 10, target, [{"op": "set_attr", "path": path, "attr": "value", "value": "1450.0"}]),
            )
            write_patch(
                root / "late",
                "b.vpatch.json",
                patch("zebra-tune", 20, target, [{"op": "set_attr", "path": path, "attr": "value", "value": "1600.0"}]),
            )
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("conflict: alpha-tune vs zebra-tune field @value path " + path + " (set_attr)", result.stdout)
            self.assertIn("conflicts: 1", result.stdout)
            failed = run_tool(["conflicts", "--fail-on-conflict", tmp])
            self.assertEqual(failed.returncode, 1)
            self.assertIn("alpha-tune vs zebra-tune", failed.stdout)

    def test_remove_and_text_conflict(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "common:/data/a.xml"
            write_patch(
                root,
                "a.vpatch.json",
                patch("cut-a", 1, target, [{"op": "remove_node", "path": "Paths/Item[text()=gone]"}]),
            )
            write_patch(
                root,
                "b.vpatch.json",
                patch("cut-b", 2, target, [{"op": "remove_node", "path": "Paths/Item[text()=gone]"}]),
            )
            write_patch(
                root,
                "c.vpatch.json",
                patch("text-a", 1, "common:/data/b.xml", [{"op": "set_text", "path": "Root/Name", "value": "one"}]),
            )
            write_patch(
                root,
                "d.vpatch.json",
                patch("text-b", 3, "common:/data/b.xml", [{"op": "set_text", "path": "Root/Name", "value": "two"}]),
            )
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("conflict: cut-a vs cut-b field #node path Paths/Item[text()=gone] (remove_node)", result.stdout)
            self.assertIn("conflict: text-a vs text-b field #text path Root/Name (set_text)", result.stdout)
            self.assertIn("conflicts: 2", result.stdout)

    def test_bitset_overlap_conflict(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "common:/data/tune/wanted.meta"
            path = "WitnessInformation/Flags"
            write_patch(
                root,
                "a.vpatch.json",
                patch("bit-a", 1, target, [{"op": "bitset_set", "path": path, "mask": "0x00000008"}]),
            )
            write_patch(
                root,
                "b.vpatch.json",
                patch("bit-b", 2, target, [{"op": "bitset_clear", "path": path, "mask": "0x00000008"}]),
            )
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn(
                "conflict: bit-a vs bit-b field #text path WitnessInformation/Flags (bitset overlap)",
                result.stdout,
            )
            self.assertIn("conflicts: 1", result.stdout)

    def test_disjoint_bitsets_and_stacked_scale_are_clean(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "common:/data/handling.meta"
            vel = "CHandlingDataMgr/HandlingData/Item[handlingName=COQUETTE]/fInitialDriveMaxFlatVel"
            write_patch(
                root,
                "scale-a.vpatch.json",
                patch("alpha-tune", 10, target, [{"op": "scale_attr", "path": vel, "attr": "value", "factor": 1.1}]),
            )
            write_patch(
                root,
                "scale-b.vpatch.json",
                patch(
                    "zebra-tune",
                    20,
                    target,
                    [
                        {"op": "scale_attr", "path": vel, "attr": "value", "factor": 1.2, "min": 10, "max": 350},
                        {"op": "add_attr", "path": vel, "attr": "value", "delta": 0.25},
                    ],
                ),
            )
            flags = "WitnessInformation/Flags"
            write_patch(
                root,
                "bit-a.vpatch.json",
                patch(
                    "bit-a",
                    1,
                    "common:/data/witness.xml",
                    [{"op": "bitset_set", "path": flags, "mask": "0x02"}],
                ),
            )
            write_patch(
                root,
                "bit-b.vpatch.json",
                patch(
                    "bit-b",
                    2,
                    "common:/data/witness.xml",
                    [{"op": "bitset_set", "path": flags, "mask": "0x04"}],
                ),
            )
            write_patch(
                root,
                "note.vpatch.json",
                patch(
                    "other",
                    3,
                    target,
                    [{"op": "set_attr", "path": vel, "attr": "note", "value": "keep"}],
                ),
            )
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("conflicts: 0", result.stdout)
            self.assertNotIn("conflict:", result.stdout)
            gated = run_tool(["conflicts", "--fail-on-conflict", tmp])
            self.assertEqual(gated.returncode, 0, gated.stdout + gated.stderr)

    def test_same_mod_is_not_a_conflict(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            target = "common:/data/a.xml"
            op = {"op": "set_text", "path": "Root/Name", "value": "x"}
            write_patch(root, "a.vpatch.json", patch("same-mod", 1, target, [op]))
            write_patch(root, "b.vpatch.json", patch("same-mod", 2, target, [dict(op, value="y")]))
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("conflicts: 0", result.stdout)

    def test_normalized_target_groups_conflicts(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            op = {"op": "set_attr", "path": "Root/Vel", "attr": "value", "value": "1"}
            write_patch(root, "a.vpatch.json", patch("low", 1, "COMMON:\\data\\handling.meta", [op]))
            write_patch(
                root,
                "b.vpatch.json",
                patch("high", 2, "common:/data//Handling.meta", [dict(op, value="2")]),
            )
            result = run_tool(["conflicts", tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("conflict: low vs high field @value path Root/Vel (set_attr)", result.stdout)

    def test_preview_example_diffs(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            handling = root / "handling.meta"
            dlc = root / "dlclist.xml"
            wanted = root / "wanted.meta"
            handling.write_text(HANDLING_XML, encoding="utf-8", newline="\n")
            dlc.write_text(DLC_XML, encoding="utf-8", newline="\n")
            wanted.write_text(WITNESS_XML, encoding="utf-8", newline="\n")
            demo = "examples/xml-patch-demo"

            handling_diff = run_tool(["preview", "--base", str(handling), demo])
            self.assertEqual(handling_diff.returncode, 0, handling_diff.stdout + handling_diff.stderr)
            self.assertIn('-      <fInitialDriveForce value="0.25" />', handling_diff.stdout)
            self.assertIn('+      <fInitialDriveForce value="0.375" />', handling_diff.stdout)
            self.assertIn('-      <fInitialDriveMaxFlatVel value="145.0" />', handling_diff.stdout)
            self.assertIn('+      <fInitialDriveMaxFlatVel value="168.0" />', handling_diff.stdout)
            self.assertIn('-      <fTractionCurveMax value="2.0" />', handling_diff.stdout)
            self.assertIn('+      <fTractionCurveMax value="2.25" />', handling_diff.stdout)
            self.assertNotIn("0.10", handling_diff.stdout)
            self.assertIn("--- handling.meta", handling_diff.stdout)

            out_file = root / "handling.diff"
            written = run_tool(["preview", "--base", str(handling), "--out", str(out_file), demo])
            self.assertEqual(written.returncode, 0, written.stdout + written.stderr)
            self.assertIn("wrote ", written.stdout)
            self.assertEqual(out_file.read_text(encoding="utf-8"), handling_diff.stdout)

            dlc_diff = run_tool(["preview", "--base", str(dlc), demo])
            self.assertEqual(dlc_diff.returncode, 0, dlc_diff.stdout + dlc_diff.stderr)
            self.assertIn("+    <Item>dlcpacks:/vice_traffic/</Item>", dlc_diff.stdout)
            self.assertNotIn("+    <Item>dlcpacks:/keep/</Item>", dlc_diff.stdout)

            witness_diff = run_tool(["preview", "--base", str(wanted), demo])
            self.assertEqual(witness_diff.returncode, 0, witness_diff.stdout + witness_diff.stderr)
            self.assertIn("-  <Flags hex=\"1\">0B000000</Flags>", witness_diff.stdout)
            self.assertIn("+  <Flags hex=\"1\">09000000</Flags>", witness_diff.stdout)
            self.assertIn('-  <Item type="WITNESS" enabled="true" />', witness_diff.stdout)
            self.assertIn('+  <Item type="WITNESS" enabled="false" />', witness_diff.stdout)

    def test_preview_scale_stack_and_clamp(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = root / "handling.meta"
            base.write_text('<Root><Vel value="100" /><Mass value="10" /></Root>', encoding="utf-8", newline="\n")
            write_patch(
                root,
                "early.vpatch.json",
                patch(
                    "alpha-tune",
                    10,
                    "common:/data/handling.meta",
                    [{"op": "scale_attr", "path": "Root/Vel", "attr": "value", "factor": 2}],
                ),
            )
            write_patch(
                root,
                "late.vpatch.json",
                patch(
                    "zebra-tune",
                    20,
                    "common:/data/handling.meta",
                    [
                        {"op": "scale_attr", "path": "Root/Vel", "attr": "value", "factor": 3, "max": 500},
                        {"op": "scale_attr", "path": "Root/Mass", "attr": "value", "factor": 4, "max": 15},
                    ],
                ),
            )
            result = run_tool(["preview", "--base", str(base), tmp])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn('+<Root><Vel value="500" /><Mass value="15" /></Root>', result.stdout)
            conflicts = run_tool(["conflicts", tmp])
            self.assertEqual(conflicts.returncode, 0, conflicts.stdout + conflicts.stderr)
            self.assertIn("conflicts: 0", conflicts.stdout)

    def test_preview_load_order(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = root / "sample.xml"
            base.write_text("<Root><Name>old</Name></Root>", encoding="utf-8", newline="\n")
            # Pass the later file first. Load order is priority, then mod, then path,
            # so the priority-50 write is the one that remains.
            high = write_patch(
                root,
                "a.vpatch.json",
                patch("late-mod", 50, "common:/data/sample.xml", [{"op": "set_text", "path": "Root/Name", "value": "high"}]),
            )
            low = write_patch(
                root,
                "z.vpatch.json",
                patch("early-mod", 1, "common:/data/sample.xml", [{"op": "set_text", "path": "Root/Name", "value": "low"}]),
            )
            result = run_tool(["preview", "--base", str(base), str(low), str(high)])
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertIn("+<Root><Name>high</Name></Root>", result.stdout)
            self.assertNotIn(">low<", result.stdout)

    def test_preview_rejects_bad_base_xml(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = root / "handling.meta"
            base.write_text("<Root><A></Root>", encoding="utf-8", newline="\n")
            write_patch(
                root,
                "ok.vpatch.json",
                patch("m", 1, "common:/data/handling.meta", [{"op": "set_text", "path": "Root/A", "value": "1"}]),
            )
            result = run_tool(["preview", "--base", str(base), tmp])
            self.assertEqual(result.returncode, 1)
            self.assertIn("XML", result.stdout)

    def test_sort_order_matches_vfs(self) -> None:
        module = load_tool()
        docs = [
            module.PatchDocument("vise.xml_patch.v1", "m", 10, "common:/data/handling.meta", "b.json", []),
            module.PatchDocument("vise.xml_patch.v1", "a", 10, "common:/data/handling.meta", "z.json", []),
            module.PatchDocument("vise.xml_patch.v1", "z", 2, "common:/data/handling.meta", "z.json", []),
            module.PatchDocument("vise.xml_patch.v1", "m", 10, "common:/data/handling.meta", "a.json", []),
        ]
        ordered = module.sort_patches(docs)
        self.assertEqual(
            [(doc.priority, doc.mod, doc.source_path) for doc in ordered],
            [(2, "z", "z.json"), (10, "a", "z.json"), (10, "m", "a.json"), (10, "m", "b.json")],
        )

    def test_normalize_vfs_paths(self) -> None:
        module = load_tool()
        self.assertEqual(
            module.normalize_vfs_path("COMMON:\\DATA\\Levels\\Americas\\dlclist.xml"),
            "common:/data/levels/americas/dlclist.xml",
        )
        self.assertEqual(
            module.normalize_vfs_path("platform:///data//ui/./loose/map.xml"),
            "platform:/data/ui/loose/map.xml",
        )
        self.assertEqual(module.normalize_vfs_path("g:\\common.rpf"), "g:/common.rpf")
        self.assertEqual(module.normalize_vfs_path("dlc_custom_01:/x64/vehicles.rpf"), "dlc_custom_01:/x64/vehicles.rpf")
        self.assertEqual(
            module.normalize_vfs_path("COMMON:/Data/caf\u00e9/MOD.xml"),
            "common:/data/caf\u00e9/mod.xml",
        )
        for rejected in (
            "common:/data/../secret.xml",
            "common:/..",
            "common:/",
            "no_colon/path.xml",
            ":/leading_colon.xml",
            "bad mount:/file.xml",
            "common:/data/bad:colon.xml",
            "common:/data/a\u0001b.xml",
            "..:/secret.xml",
            ".:/file.xml",
            "",
        ):
            self.assertIsNone(module.normalize_vfs_path(rejected), rejected)


if __name__ == "__main__":
    unittest.main()
