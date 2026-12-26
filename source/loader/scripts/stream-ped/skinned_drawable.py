"""RAGE9 (GTA VI 1.0.2.1) skinned drawable (.zdr / .zdd) encoder & inspector.

Extends `scripts/stream-prop/{drawable_write,zdr,rsc8}` with the binary
structures required for skinned character drawables and drawable dictionaries:

  * `pgDictionary` (`.zdd`): sorted 32-bit name hash table (`+0x20` codes,
    `+0x28` count, `+0x30` entry pointers, `+0x38` count).
  * `grmModel` bone palette (`+0x28` pointer, `+0x30` low count byte,
    `geom+0x2C` full u16 count): reads both `Palette::Hashes` (u32 JOAAT bone
    hashes) and `Palette::Own` (bitmask / skeleton index) and remaps GLB
    `SKEL_*` joint indices into donor palette slots.
  * SOA skinned vertex channels matching `openrage` (`streams.rs`):
      - Channel 0: Position (quantized 24:24:16 `enc=0x10` or float3 `enc=0x06`)
      - Channel 4: Normal (octahedral `enc=0x29`/`0x18` or float3 `enc=0x06`)
      - Channels 16, 17: BlendWeights (`enc=0x1C`, 4 x u8 normalized to 255)
      - Channels 20, 21: BlendIndices (`enc=0x1E` 4x u8, `0x0C` 4x u16,
        `0x03` 4x u32, `0x3E` 1x u8, `0x39` 1x u16)
      - Channels 24..26: Vertex colors (`enc=0x1C`, 4 x u8)
      - Channels 28..32: UVs (`enc=0x10` float2 or `enc=0x26` snorm16)
  * Donor-clone `transplant_skinned(...)` and `transplant_zdd_entry(...)`
    updating every `0x60000000` physical pointer, FNV-1a 64 geometry hash
    (`& ~0xFF`), AABBs, and uncompressed `RSC8` header for `vise-vfs`.
"""

from __future__ import annotations

import math
import os
import struct
import sys
from dataclasses import dataclass
from typing import Dict, List, Optional, Sequence, Tuple

_STREAM_PROP_DIR = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "stream-prop"))
if _STREAM_PROP_DIR not in sys.path:
    sys.path.insert(0, _STREAM_PROP_DIR)

import drawable_write  # noqa: E402
import rsc8  # noqa: E402
import zdr  # noqa: E402
from rhash import joaat  # noqa: E402

# RAGE9 SOA vertex channel indices (measured against openrage streams.rs).
CH_POSITION = 0
CH_NORMAL = 4
CH_TANGENT_0 = 8
CH_BLEND_WEIGHTS_0 = 16
CH_BLEND_WEIGHTS_1 = 17
CH_BLEND_INDICES_0 = 20
CH_BLEND_INDICES_1 = 21
CH_COLOR_FIRST = 24
CH_COLOR_LAST = 26
CH_UV_FIRST = 28
CH_UV_LAST = 32

# DXGI-like encoding tags in vertex declaration (+0x104 + channel).
ENC_FLOAT3 = 0x06
ENC_USHORT4 = 0x0C
ENC_FLOAT2_OR_QPOS = 0x10
ENC_PACKED_10_10_10 = 0x18
ENC_UNORM4 = 0x1C
ENC_UBYTE4 = 0x1E
ENC_SNORM2 = 0x26
ENC_OCT_NORMAL = 0x29
ENC_USHORT1 = 0x39
ENC_UBYTE1 = 0x3E
ENC_UINT4 = 0x03


@dataclass
class SkinnedMesh:
    """In-memory skinned triangle mesh in RAGE Z-up coordinates."""

    pos: List[Tuple[float, float, float]]
    nrm: List[Tuple[float, float, float]]
    uv: List[Tuple[float, float]]
    tris: List[Tuple[int, int, int]]
    joints: List[Tuple[int, int, int, int]]
    weights: List[Tuple[float, float, float, float]]
    joint_names: List[str]

    def bounds(self) -> Tuple[Tuple[float, float, float], Tuple[float, float, float]]:
        lo = tuple(min(p[k] for p in self.pos) for k in range(3))
        hi = tuple(max(p[k] for p in self.pos) for k in range(3))
        return lo, hi


@dataclass
class BonePalette:
    kind: str  # "hashes" or "own"
    count: int
    hashes: List[int]  # non-empty for "hashes"


def quantize_weights_u8(weights: Sequence[float]) -> Tuple[int, int, int, int]:
    """Quantize up to 4 blend weights into 4 u8 bytes whose sum is exactly 255."""
    w = [max(0.0, float(weights[i]) if i < len(weights) else 0.0) for i in range(4)]
    total = sum(w)
    if total <= 1e-9:
        return (255, 0, 0, 0)
    scaled = [x / total * 255.0 for x in w]
    floors = [int(math.floor(x)) for x in scaled]
    rem = 255 - sum(floors)
    # Distribute rounding remainder to lanes with largest fractional parts.
    order = sorted(range(4), key=lambda i: (scaled[i] - floors[i], w[i]), reverse=True)
    for k in range(rem):
        floors[order[k % 4]] += 1
    return (floors[0], floors[1], floors[2], floors[3])


def read_pg_dictionary(r: zdr.Resource, at: int = 0) -> List[Tuple[int, int]]:
    """Parse a RAGE9 `pgDictionary` header (`.zdd`/`.ztd`) at system offset `at`.

    Returns `[(name_hash32, entry_sys_offset), ...]`, asserting sorted ascending codes.
    """
    codes_ptr = r.sp(at + 0x20)
    code_count = zdr.u16(r.sys, at + 0x28)
    entries_ptr = r.sp(at + 0x30)
    entry_count = zdr.u16(r.sys, at + 0x38)
    if code_count != entry_count:
        raise ValueError(f"pgDictionary count mismatch: codes={code_count}, entries={entry_count}")
    if code_count == 0:
        return []
    if codes_ptr is None or entries_ptr is None:
        raise ValueError("pgDictionary has non-zero count with null pointer")
    out: List[Tuple[int, int]] = []
    prev_code = -1
    for i in range(code_count):
        code = zdr.u32(r.sys, codes_ptr + i * 4)
        if code < prev_code:
            raise ValueError(f"pgDictionary codes not sorted ascending at index {i}")
        prev_code = code
        entry_off = r.sp(entries_ptr + i * 8)
        if entry_off is None:
            raise ValueError(f"pgDictionary entry {i} pointer is null/out-of-range")
        out.append((code, entry_off))
    return out


def find_zdd_entry(r: zdr.Resource, entry_name_or_hash: object, at: int = 0) -> int:
    """Locate a drawable entry inside a `.zdd` `pgDictionary` by name or u32 hash."""
    want = entry_name_or_hash if isinstance(entry_name_or_hash, int) else joaat(str(entry_name_or_hash))
    entries = read_pg_dictionary(r, at)
    for code, off in entries:
        if code == want:
            return off
    raise KeyError(f"entry {entry_name_or_hash!r} (0x{want:08X}) not found in pgDictionary ({len(entries)} entries)")


def read_model_palette(r: zdr.Resource, model_at: int, geom_at: Optional[int] = None) -> BonePalette:
    """Read a `grmModel` bone palette (`Palette::Hashes` or `Palette::Own`)."""
    low_count = r.sys[model_at + 0x30]
    count = low_count
    if geom_at is not None:
        full_count = zdr.u16(r.sys, geom_at + 0x2C)
        if full_count > 255 and (full_count & 0xFF) == low_count:
            count = full_count
    pal_ptr = r.sp(model_at + 0x28)
    if pal_ptr is None or count == 0:
        return BonePalette("own", count, [])
    # Heuristic matching openrage: Palette::Hashes stores `count` u32 JOAAT hashes
    # (typically distinct non-zero 32-bit values) whereas a bitmask has ceil(count/32) words.
    if pal_ptr + count * 4 <= len(r.sys):
        words = [zdr.u32(r.sys, pal_ptr + i * 4) for i in range(count)]
        non_zero = [w for w in words if w != 0]
        if non_zero and len(non_zero) == len(set(non_zero)) and any(w > 0xFFFF for w in non_zero):
            return BonePalette("hashes", count, words)
    return BonePalette("own", count, [])


def build_joint_remap(
    joint_names: Sequence[str],
    palette: BonePalette,
    fallback_slot: int = 0,
) -> Dict[int, int]:
    """Map source GLB joint indices to donor palette slot indices."""
    remap: Dict[int, int] = {}
    if palette.kind == "hashes" and palette.hashes:
        hash_to_slot = {h: i for i, h in enumerate(palette.hashes) if h != 0}
        for ji, name in enumerate(joint_names):
            h = joaat(name)
            if h in hash_to_slot:
                remap[ji] = hash_to_slot[h]
            else:
                # Case-sensitive fallback if donor stored raw hash
                remap[ji] = fallback_slot
    else:
        limit = max(1, palette.count)
        for ji in range(len(joint_names)):
            remap[ji] = min(ji, limit - 1)
    return remap


def skinned_vertex_buffer(
    old_vb: bytes,
    slots: Sequence[Tuple[int, int, int, int]],
    mesh: SkinnedMesh,
    colours: Dict[int, bytes],
    joint_remap: Dict[int, int],
) -> Tuple[bytes, Dict[int, int], int]:
    """Build an SOA vertex buffer supporting both static and skinned RAGE9 channels."""
    n = len(mesh.pos)
    order = sorted(slots, key=lambda s: s[1])
    offsets: Dict[int, int] = {}
    at = 128
    for s, _off, size, _enc in order:
        at += (-at) % 4
        offsets[s] = at
        at += n * size
    at += (-at) % 4
    out = bytearray(at)
    out[:128] = old_vb[:128]

    axis_of_part = (2, 1, 0)
    bits = (24, 24, 16)
    lo: List[float] = []
    scale: List[float] = []
    for k in range(3):
        vals = [p[axis_of_part[k]] for p in mesh.pos]
        mn, mx = min(vals), max(vals)
        lo.append(mn)
        scale.append((mx - mn) / ((1 << bits[k]) - 1) if mx > mn else 1e-9)
    uv_scale = zdr.f32(old_vb, 124) or 4.0

    for s, _off, size, enc in order:
        o = offsets[s]
        for i in range(n):
            if s == CH_POSITION:
                if enc == ENC_FLOAT3 and size == 12:
                    struct.pack_into("<3f", out, o + i * 12, *mesh.pos[i])
                else:
                    parts = [
                        max(0, min((1 << bits[k]) - 1, round((mesh.pos[i][axis_of_part[k]] - lo[k]) / scale[k])))
                        for k in range(3)
                    ]
                    q = (
                        (parts[0] & 0xFFFFFF) << 8
                        | (parts[1] & 0xFF)
                        | ((parts[1] >> 8) & 0xFFFF) << 32
                        | (parts[2] & 0xFFFF) << 48
                    )
                    struct.pack_into("<Q", out, o + i * 8, q)
            elif s == CH_NORMAL:
                if enc == ENC_FLOAT3 and size == 12:
                    struct.pack_into("<3f", out, o + i * 12, *mesh.nrm[i])
                else:
                    struct.pack_into("<I", out, o + i * 4, drawable_write.octahedral(mesh.nrm[i]))
            elif CH_TANGENT_0 <= s <= CH_TANGENT_0 + 3 and size == 4:
                # Neutral tangent aligned along +X with positive handedness bit.
                struct.pack_into("<I", out, o + i * 4, drawable_write.octahedral((1.0, 0.0, 0.0)))
            elif s == CH_BLEND_WEIGHTS_0 and size == 4 and enc == ENC_UNORM4:
                q4 = quantize_weights_u8(mesh.weights[i])
                struct.pack_into("<4B", out, o + i * 4, *q4)
            elif s == CH_BLEND_WEIGHTS_1 and size == 4 and enc == ENC_UNORM4:
                struct.pack_into("<4B", out, o + i * 4, 0, 0, 0, 0)
            elif s == CH_BLEND_INDICES_0:
                remapped = [joint_remap.get(j, 0) for j in mesh.joints[i]]
                if enc == ENC_UBYTE4 and size == 4:
                    struct.pack_into("<4B", out, o + i * 4, *(j & 0xFF for j in remapped))
                elif enc == ENC_USHORT4 and size == 8:
                    struct.pack_into("<4H", out, o + i * 8, *(j & 0xFFFF for j in remapped))
                elif enc == ENC_UINT4 and size == 16:
                    struct.pack_into("<4I", out, o + i * 16, *(j & 0xFFF for j in remapped))
                elif enc == ENC_UBYTE1 and size == 1:
                    out[o + i] = remapped[0] & 0xFF
                elif enc == ENC_USHORT1 and size == 2:
                    struct.pack_into("<H", out, o + i * 2, remapped[0] & 0xFFFF)
                else:
                    raise ValueError(f"unsupported blend index channel {s} (size={size}, enc={enc:#x})")
            elif s == CH_BLEND_INDICES_1:
                # Zero out secondary 4-bone influence indices.
                out[o + i * size:o + (i + 1) * size] = bytes(size)
            elif s == 29 and s in colours:
                out[o + i * size:o + (i + 1) * size] = colours[s]
            elif CH_COLOR_FIRST <= s <= CH_COLOR_LAST and size == 4 and enc == ENC_UNORM4:
                out[o + i * 4:o + i * 4 + 4] = colours.get(s, drawable_write.COLOUR)
            elif CH_UV_FIRST <= s <= CH_UV_LAST and enc == ENC_FLOAT2_OR_QPOS and size == 8:
                struct.pack_into("<2f", out, o + i * 8, *mesh.uv[i])
            elif CH_UV_FIRST <= s <= CH_UV_LAST and enc == ENC_SNORM2 and size == 4:
                u, v = mesh.uv[i]
                struct.pack_into(
                    "<2h",
                    out,
                    o + i * 4,
                    *(max(-32767, min(32767, round(c / uv_scale * 32767))) for c in (u, v)),
                )
            else:
                raise ValueError(f"unsupported vertex channel {s} (size={size}, enc={enc:#x})")

    old_offset = {off: s for s, off, _size, _enc in slots}
    for w_at in range(0, 92, 4):
        w = zdr.u32(old_vb, w_at)
        if w == 0:
            continue
        s = old_offset.get(w >> 7)
        if s is None:
            raise ValueError(f"vertex header word {w:#x} names no channel")
        struct.pack_into("<I", out, w_at, offsets[s] << 7 | (w & 0x7F))
    struct.pack_into("<3f", out, 96, *lo)
    struct.pack_into("<I", out, 108, 0)
    struct.pack_into("<3f", out, 112, *scale)
    vwords = sum(size for _s, _off, size, _enc in slots) // 4
    return bytes(out), offsets, vwords


def _nothing_skinned(mesh: SkinnedMesh) -> SkinnedMesh:
    lo, hi = mesh.bounds()
    c = tuple((lo[k] + hi[k]) / 2.0 for k in range(3))
    uv0 = mesh.uv[0] if mesh.uv else (0.5, 0.5)
    return SkinnedMesh(
        pos=[c, c, c],
        nrm=[(0.0, 1.0, 0.0)] * 3,
        uv=[uv0, uv0, uv0],
        tris=[(0, 1, 2)],
        joints=[(0, 0, 0, 0)] * 3,
        weights=[(1.0, 0.0, 0.0, 0.0)] * 3,
        joint_names=list(mesh.joint_names),
    )


def _transplant_drawable_at(
    r: zdr.Resource,
    drawable_at: int,
    lod_meshes: Sequence[SkinnedMesh],
    shader: int = 0,
    lod_dist: Optional[Sequence[float]] = None,
) -> None:
    dr = zdr.Drawable(r, at=drawable_at)
    sys_ = r.sys
    new_blob: Dict[int, bytes] = {}
    old_len: Dict[int, int] = {}
    formats: Dict[int, Tuple[int, Dict[int, int]]] = {}

    for li, lod in enumerate(dr.lods):
        if not lod:
            continue
        mesh_for_lod = lod_meshes[min(li, len(lod_meshes) - 1)]
        for mi, model in enumerate(lod):
            placed = (
                drawable_write.place([(shader, mesh_for_lod)], model.shaders, dr.shader_names)
                if mi == 0
                else {}
            )
            boxes = []
            for gi, g in enumerate(model.geometries):
                part_shader, m = placed.get(gi, (None, None))
                if m is None:
                    m = _nothing_skinned(mesh_for_lod)
                palette = read_model_palette(r, model.at, g.at)
                remap = build_joint_remap(m.joint_names, palette)
                old_vb = r.gfx[g.vb.data:g.vb.data + 128]
                colours: Dict[int, bytes] = {}
                for s, off, size, enc in g.slots:
                    if (enc == ENC_UNORM4 and size == 4 and CH_COLOR_FIRST <= s <= CH_COLOR_LAST) or s == 29:
                        colours[s] = bytes(r.gfx[g.vb.data + off:g.vb.data + off + size])
                vb, offsets, vwords = skinned_vertex_buffer(old_vb, g.slots, m, colours, remap)
                ib, nc, tris, refs = drawable_write.index_buffer(m)

                fmt = g.format
                if fmt in formats and formats[fmt] != (len(m.pos), offsets):
                    raise ValueError("two geometries share a vertex format with different vertex counts")
                formats[fmt] = (len(m.pos), offsets)
                for s, off in offsets.items():
                    struct.pack_into("<I", sys_, fmt + s * 4, off)
                old_flags = zdr.u32(sys_, fmt + 0x138)
                struct.pack_into("<I", sys_, fmt + 0x138, len(m.pos) << 10 | vwords << 4 | (old_flags & 0xF))
                struct.pack_into("<I", sys_, g.vb_at + 8, len(vb) // 4)
                struct.pack_into("<I", sys_, g.ib_at + 8, len(ib) // 4)
                struct.pack_into("<II", sys_, g.desc + 8, nc | tris << 16, refs << 8)
                # RAGE9 geometry hash sits at g.at + 0x48 (and legacy +0x30 in prop fixtures)
                h64 = drawable_write.fnv64(vb + ib) & ~0xFF
                if g.at + 0x50 <= len(sys_):
                    struct.pack_into("<Q", sys_, g.at + 0x48, h64)
                old_len[g.vb.data] = g.vb.count * 4
                old_len[g.ib.data] = g.ib.count * 4
                for old, new in ((g.vb.data, vb), (g.ib.data, ib)):
                    if old in new_blob and new_blob[old] != new:
                        raise ValueError("two geometries share a physical buffer")
                    new_blob[old] = new
                boxes.append(m.bounds())
                if part_shader is not None:
                    sl = r.sp(model.at + 32)
                    if sl is not None:
                        struct.pack_into("<H", sys_, sl + gi * 2, part_shader)

            ball = r.sp(model.at + 24)
            if ball is not None and boxes:
                lo = tuple(min(b[0][k] for b in boxes) for k in range(3))
                hi = tuple(max(b[1][k] for b in boxes) for k in range(3))
                drawable_write.write_box(sys_, ball, lo, hi)
                for gi, (blo, bhi) in enumerate(boxes):
                    drawable_write.write_box(sys_, ball + 32 * (gi + 1), blo, bhi)

    lo, hi = lod_meshes[0].bounds()
    centre = tuple((lo[k] + hi[k]) / 2.0 for k in range(3))
    radius = max(math.dist(p, centre) for p in lod_meshes[0].pos)
    struct.pack_into("<3ff3f", sys_, drawable_at + 32, *centre, radius, *lo)
    struct.pack_into("<3f", sys_, drawable_at + 64, *hi)
    if lod_dist:
        for k, dist in enumerate(lod_dist[:4]):
            if zdr.u32(sys_, drawable_at + 112 + 4 * k) != 0:
                struct.pack_into("<f", sys_, drawable_at + 112 + 4 * k, dist)

    # Relocate physical graphics section and patch all 0x60000000 pointers.
    ptrs = [o for o in range(0, len(sys_) - 7, 8) if zdr.GFX <= zdr.u64(sys_, o) < zdr.GFX + len(r.gfx)]
    targets = sorted({zdr.u64(sys_, o) - zdr.GFX for o in ptrs})
    for t in targets:
        for old in new_blob:
            if old < t < old + old_len[old]:
                raise ValueError(f"pointer leads into the middle of replaced buffer at {t:#x}")
    gfx = bytearray()
    placed_map: Dict[int, int] = {}
    for k, t in enumerate(targets):
        gfx += bytes(-len(gfx) % 256)
        placed_map[t] = len(gfx)
        if t in new_blob:
            gfx += new_blob[t]
        else:
            nxt = targets[k + 1] if k + 1 < len(targets) else len(r.gfx)
            gfx += r.gfx[t:nxt]
    for o in ptrs:
        struct.pack_into("<Q", sys_, o, zdr.GFX + placed_map[zdr.u64(sys_, o) - zdr.GFX])
    r.gfx = gfx


def transplant_skinned(
    donor_data: bytes,
    sys_flags: int,
    gfx_flags: int,
    lod_meshes: Sequence[SkinnedMesh],
    shader: int = 0,
    lod_dist: Optional[Sequence[float]] = None,
) -> bytes:
    """Donor-clone a standalone skinned `.zdr` drawable and return uncompressed RSC8 bytes."""
    sys_size = sys_flags & rsc8.SYSTEM_SIZE_MASK
    gfx_size = gfx_flags & rsc8.GRAPHICS_SIZE_MASK
    r = zdr.Resource(donor_data, sys_size)
    if len(r.gfx) != gfx_size:
        raise ValueError(f"donor graphics size mismatch: actual={len(r.gfx)}, flags={gfx_size}")
    _transplant_drawable_at(r, 0, lod_meshes, shader=shader, lod_dist=lod_dist)
    return rsc8.resource(r.sys, r.gfx, sys_flags, gfx_flags)


def transplant_zdd_entry(
    donor_zdd_data: bytes,
    sys_flags: int,
    gfx_flags: int,
    entry_name_or_hash: object,
    lod_meshes: Sequence[SkinnedMesh],
    shader: int = 0,
    lod_dist: Optional[Sequence[float]] = None,
) -> bytes:
    """Donor-clone one drawable entry inside a `.zdd` `pgDictionary` and return RSC8 bytes."""
    sys_size = sys_flags & rsc8.SYSTEM_SIZE_MASK
    gfx_size = gfx_flags & rsc8.GRAPHICS_SIZE_MASK
    r = zdr.Resource(donor_zdd_data, sys_size)
    if len(r.gfx) != gfx_size:
        raise ValueError(f"donor .zdd graphics size mismatch: actual={len(r.gfx)}, flags={gfx_size}")
    entry_at = find_zdd_entry(r, entry_name_or_hash, at=0)
    _transplant_drawable_at(r, entry_at, lod_meshes, shader=shader, lod_dist=lod_dist)
    return rsc8.resource(r.sys, r.gfx, sys_flags, gfx_flags)
