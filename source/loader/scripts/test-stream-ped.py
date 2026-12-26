"""Unit tests for VISE's custom ped & character rig toolchain (`scripts/stream-ped/`)."""

from __future__ import annotations

import json
import os
import struct
import sys
import tempfile
import unittest
from pathlib import Path

_REPO = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(_REPO / "scripts" / "stream-ped"))
sys.path.insert(0, str(_REPO / "scripts" / "stream-prop"))

import glb_split  # noqa: E402
import ped_rig_pack  # noqa: E402
import roblox_jason_preset  # noqa: E402
import rsc8  # noqa: E402
import skinned_drawable  # noqa: E402
import zdr  # noqa: E402
from rhash import joaat  # noqa: E402


def _make_synthetic_skinned_donor(palette_bones: list[str], wrap_as_zdd: str | None = None):
    """Build a minimal valid RAGE9 skinned `.zdr` (or `.zdd` pgDictionary) donor resource."""
    sys_buf = bytearray(0x800)
    gfx_buf = bytearray(0x400)

    def set_sp(off: int, target: int) -> None:
        struct.pack_into("<Q", sys_buf, off, zdr.SYS + target)

    def set_gp(off: int, target: int) -> None:
        struct.pack_into("<Q", sys_buf, off, zdr.GFX + target)

    dr_at = 0x000
    if wrap_as_zdd is not None:
        dr_at = 0x100
        # pgDictionary root at 0x000: codes at 0x50, entries at 0x60
        struct.pack_into("<Q", sys_buf, 0x10, 0)
        struct.pack_into("<Q", sys_buf, 0x18, 1)
        set_sp(0x20, 0x50)
        struct.pack_into("<H", sys_buf, 0x28, 1)
        set_sp(0x30, 0x60)
        struct.pack_into("<H", sys_buf, 0x38, 1)
        struct.pack_into("<I", sys_buf, 0x50, joaat(wrap_as_zdd))
        set_sp(0x60, dr_at)

    # Offsets inside sys_buf
    shader_grp = dr_at + 0x100
    shader_ptr_list = dr_at + 0x130
    shader_obj = dr_at + 0x140
    lod0_grp = dr_at + 0x160
    model_ptr_list = dr_at + 0x170
    model_at = dr_at + 0x180
    geom_ptr_list = dr_at + 0x1C0
    shader_idx_list = dr_at + 0x1D0
    boxes_at = dr_at + 0x1E0  # union + 1 geom box = 64 bytes
    palette_at = dr_at + 0x220
    geom_at = dr_at + 0x280
    vb_at = dr_at + 0x2E0
    desc_at = dr_at + 0x340
    ib_at = dr_at + 0x360
    fmt_at = dr_at + 0x3C0  # 0x140 bytes -> ends at dr_at + 0x500
    name_at = dr_at + 0x510

    # Drawable root
    set_sp(dr_at + 16, shader_grp)
    set_sp(dr_at + 80, lod0_grp)
    struct.pack_into("<f", sys_buf, dr_at + 112, 25.0)
    set_sp(dr_at + 168, name_at)
    sys_buf[name_at:name_at + 10] = b"donor_ped\x00"

    # Shader group (1 shader)
    set_sp(shader_grp + 16, shader_ptr_list)
    struct.pack_into("<H", sys_buf, shader_grp + 24, 1)
    set_sp(shader_ptr_list, shader_obj)
    struct.pack_into("<I", sys_buf, shader_obj, joaat("ped_default"))

    # LOD 0 -> 1 model
    set_sp(lod0_grp, model_ptr_list)
    struct.pack_into("<H", sys_buf, lod0_grp + 8, 1)
    set_sp(model_ptr_list, model_at)

    # Model
    set_sp(model_at + 8, geom_ptr_list)
    struct.pack_into("<H", sys_buf, model_at + 16, 1)
    set_sp(model_at + 24, boxes_at)
    set_sp(model_at + 32, shader_idx_list)
    set_sp(model_at + 40, palette_at)
    sys_buf[model_at + 0x30] = len(palette_bones) & 0xFF
    sys_buf[model_at + 0x34] = 0x01
    struct.pack_into("<H", sys_buf, model_at + 0x36, 1)
    for i, bname in enumerate(palette_bones):
        struct.pack_into("<I", sys_buf, palette_at + i * 4, joaat(bname))

    set_sp(geom_ptr_list, geom_at)
    struct.pack_into("<H", sys_buf, shader_idx_list, 0)

    # Geometry
    set_sp(geom_at + 8, vb_at)
    struct.pack_into("<H", sys_buf, geom_at + 0x2C, len(palette_bones))
    set_sp(geom_at + 64, desc_at)
    set_sp(desc_at, ib_at)

    # Vertex buffer object + Index buffer object
    vb_gfx_off = 0x000
    ib_gfx_off = 0x200
    struct.pack_into("<IHH I", sys_buf, vb_at + 8, 0x200 // 4, 4, 9, 0x1601)
    set_gp(vb_at + 24, vb_gfx_off)
    set_sp(vb_at + 64, fmt_at)

    struct.pack_into("<IHH I", sys_buf, ib_at + 8, 0x100 // 4, 4, 8, 0x1380)
    set_gp(ib_at + 24, ib_gfx_off)

    # Vertex format with skinned SOA channels:
    #   0: Position (8B, enc 0x10)
    #   4: Normal (4B, enc 0x29)
    #  16: BlendWeights (4B, enc 0x1C)
    #  20: BlendIndices (4B, enc 0x1E)
    #  28: UV0 (8B, enc 0x10)
    slot_defs = [
        (0, 128, 8, 0x10),
        (4, 152, 4, 0x29),
        (16, 164, 4, 0x1C),
        (20, 176, 4, 0x1E),
        (28, 188, 8, 0x10),
    ]
    for idx_w, (s, off_b, sz, enc) in enumerate(slot_defs):
        struct.pack_into("<I", sys_buf, fmt_at + s * 4, off_b)
        sys_buf[fmt_at + 0xD0 + s] = sz
        sys_buf[fmt_at + 0x104 + s] = enc
        # Populate donor VB 128-byte header words pointing at old channel offsets
        struct.pack_into("<I", gfx_buf, vb_gfx_off + idx_w * 4, (off_b << 7) | (s & 0x7F))
    struct.pack_into("<f", gfx_buf, vb_gfx_off + 124, 4.0)
    struct.pack_into("<I", sys_buf, fmt_at + 0x138, (3 << 10) | (7 << 4) | 0x1)

    sys_flags = len(sys_buf) | 0xB
    gfx_flags = len(gfx_buf) | 0x1
    return bytes(sys_buf + gfx_buf), sys_flags, gfx_flags


class StreamPedTests(unittest.TestCase):
    def test_roblox_preset_and_glb_splitter(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            glb_path, png_path = roblox_jason_preset.generate(tmp_path)
            self.assertTrue(glb_path.exists() and glb_path.stat().st_size > 100_000)
            self.assertTrue(png_path.exists() and png_path.read_bytes()[:8] == b"\x89PNG\r\n\x1a\n")

            parsed = glb_split.load_glb(glb_path)
            self.assertEqual(len(parsed.joint_names), 15)
            self.assertIn("SKEL_Head", parsed.joint_names)
            # RAGE Z-up height check (~1.835m crown stud)
            zs = [p[2] for p in parsed.primitives[0].pos]
            self.assertLess(min(zs), 0.02)
            self.assertGreater(max(zs), 1.80)

            parts_dir = tmp_path / "parts"
            manifest = glb_split.split_glb_to_parts(glb_path, parts_dir, model_prefix="roblox_jason")
            part_ids = {p["id"] for p in manifest["parts"]}
            # All 15 R15 limbs + bandana + goatee = 17 parts
            self.assertEqual(len(part_ids), 17)
            self.assertIn("head", part_ids)
            self.assertIn("bandana", part_ids)
            self.assertIn("goatee", part_ids)
            for p in manifest["parts"]:
                obj_file = parts_dir / p["obj"]
                self.assertTrue(obj_file.exists())
                self.assertGreater(p["triangles"], 0)

    def test_ped_rig_pack_generates_valid_mod_package(self):
        with tempfile.TemporaryDirectory() as tmp:
            pkg_dir = ped_rig_pack.pack_ped_rig(
                out_root=Path(tmp),
                pkg_id="roblox_jason",
                display_name="Roblox Jason",
                preset="roblox_jason",
            )
            mod_json = json.loads((pkg_dir / "vise.mod.json").read_text(encoding="utf-8"))
            self.assertEqual(mod_json["schema"], "vise.mod.v1")
            self.assertEqual(mod_json["id"], "roblox_jason")
            self.assertEqual(mod_json["entry"], "scripts/main.luau")

            rig_json = json.loads((pkg_dir / "ped_rig.json").read_text(encoding="utf-8"))
            self.assertEqual(rig_json["schema"], "vise.ped_rig.v1")
            self.assertEqual(len(rig_json["parts"]), 17)

            main_luau = (pkg_dir / "scripts" / "main.luau").read_text(encoding="utf-8")
            self.assertIn('require("body_rig")', main_luau)
            self.assertIn("BodyRig.new", main_luau)
            self.assertTrue((pkg_dir / "textures" / "roblox_jason_atlas.png").exists())

    def test_quantize_weights_sums_to_255(self):
        for w in [(1.0, 0.0, 0.0, 0.0), (0.72, 0.28, 0.0, 0.0), (0.333, 0.333, 0.334, 0.0), (0.0, 0.0, 0.0, 0.0)]:
            q = skinned_drawable.quantize_weights_u8(w)
            self.assertEqual(sum(q), 255)
            self.assertTrue(all(0 <= x <= 255 for x in q))

    def test_skinned_zdr_and_zdd_donor_transplant(self):
        bones = ["SKEL_Pelvis", "SKEL_Spine3", "SKEL_Head", "SKEL_L_UpperArm"]
        mesh = skinned_drawable.SkinnedMesh(
            pos=[(0.0, 0.0, 0.9), (0.2, 0.0, 1.4), (0.0, 0.1, 1.7), (-0.2, 0.0, 1.4)],
            nrm=[(0.0, 1.0, 0.0)] * 4,
            uv=[(0.1, 0.2), (0.4, 0.5), (0.6, 0.8), (0.9, 0.1)],
            tris=[(0, 1, 2), (0, 2, 3)],
            joints=[(0, 0, 0, 0), (3, 1, 0, 0), (2, 0, 0, 0), (1, 0, 0, 0)],
            weights=[(1.0, 0.0, 0.0, 0.0), (0.72, 0.28, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
            joint_names=bones,
        )

        # 1) Standalone .zdr skinned transplant
        donor, sf, gf = _make_synthetic_skinned_donor(bones, wrap_as_zdd=None)
        out_zdr = skinned_drawable.transplant_skinned(donor, sf, gf, [mesh])
        magic, _ver, out_sf, out_gf = struct.unpack_from("<4I", out_zdr, 0)
        self.assertEqual(magic, rsc8.MAGIC)
        out_sys_sz = out_sf & rsc8.SYSTEM_SIZE_MASK
        out_gfx_sz = out_gf & rsc8.GRAPHICS_SIZE_MASK
        self.assertEqual(len(out_zdr), rsc8.HEADER_SIZE + out_sys_sz + out_gfx_sz)

        # Re-read the written skinned vertex buffer and verify BlendWeights + BlendIndices
        r_out = zdr.Resource(out_zdr[rsc8.HEADER_SIZE:], out_sys_sz)
        dr_out = zdr.Drawable(r_out)
        g_out = dr_out.lods[0][0].geometries[0]
        self.assertEqual(g_out.vertices, 4)
        slot_map = {s: (off, sz, enc) for s, off, sz, enc in g_out.slots}
        w_off = g_out.vb.data + slot_map[16][0]
        i_off = g_out.vb.data + slot_map[20][0]
        # Vertex 1 has 0.72 SKEL_L_UpperArm (slot 3) + 0.28 SKEL_Spine3 (slot 1)
        w1 = struct.unpack_from("<4B", r_out.gfx, w_off + 4)
        i1 = struct.unpack_from("<4B", r_out.gfx, i_off + 4)
        self.assertEqual(sum(w1), 255)
        self.assertGreater(w1[0], 180)
        self.assertEqual(i1[:2], (3, 1))

        # 2) .zdd pgDictionary entry transplant
        donor_zdd, zsf, zgf = _make_synthetic_skinned_donor(bones, wrap_as_zdd="player_jason_uppr_000")
        out_zdd = skinned_drawable.transplant_zdd_entry(donor_zdd, zsf, zgf, "player_jason_uppr_000", [mesh])
        zmagic, _zver, out_zsf, out_zgf = struct.unpack_from("<4I", out_zdd, 0)
        self.assertEqual(zmagic, rsc8.MAGIC)
        rz = zdr.Resource(out_zdd[rsc8.HEADER_SIZE:], out_zsf & rsc8.SYSTEM_SIZE_MASK)
        entry_off = skinned_drawable.find_zdd_entry(rz, "player_jason_uppr_000")
        drz = zdr.Drawable(rz, at=entry_off)
        self.assertEqual(drz.lods[0][0].geometries[0].vertices, 4)


if __name__ == "__main__":
    unittest.main()
