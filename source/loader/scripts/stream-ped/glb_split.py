"""Pure-stdlib glTF 2.0 (.glb) skinned mesh parser and RAGE9 per-bone splitter.

Reads a glTF 2.0 binary (`.glb`) containing one or more skinned primitives with
`POSITION`, `NORMAL`, `TEXCOORD_0`, `JOINTS_0`, and `WEIGHTS_0`, converts from
glTF Y-up (-Z forward) into RAGE Z-up (+Y forward):

    (x, y, z)_rage = (x, -z, y)_gltf

and either:
  * exposes the parsed skinned mesh (positions, normals, UVs, 4-bone joint
    indices & weights, joint names, world pivots, triangles) for RAGE9 skinned
    drawable packing (`skinned_drawable.py`), or
  * splits rigid/articulated meshes by dominant joint into per-bone local-origin
    Wavefront `.obj` files (centered at each bone's pivot) plus a JSON rig
    manifest for VISE's modular `BodyRig` pipeline (`ped_rig_pack.py`).
"""

from __future__ import annotations

import argparse
import json
import math
import os
import struct
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

GLB_MAGIC = b"glTF"
CHUNK_JSON = b"JSON"
CHUNK_BIN = b"BIN\x00"

COMPONENT_FMT = {
    5120: ("b", 1),  # BYTE
    5121: ("B", 1),  # UNSIGNED_BYTE
    5122: ("h", 2),  # SHORT
    5123: ("H", 2),  # UNSIGNED_SHORT
    5125: ("I", 4),  # UNSIGNED_INT
    5126: ("f", 4),  # FLOAT
}

TYPE_COUNT = {
    "SCALAR": 1,
    "VEC2": 2,
    "VEC3": 3,
    "VEC4": 4,
    "MAT2": 4,
    "MAT3": 9,
    "MAT4": 16,
}

# Canonical part IDs for standard GTA humanoid SKEL_* joints.
JOINT_PART_MAP: Dict[str, str] = {
    "SKEL_Pelvis": "pelvis",
    "SKEL_Spine3": "torso",
    "SKEL_Head": "head",
    "SKEL_L_UpperArm": "l_upper_arm",
    "SKEL_L_Forearm": "l_forearm",
    "SKEL_L_Hand": "l_hand",
    "SKEL_R_UpperArm": "r_upper_arm",
    "SKEL_R_Forearm": "r_forearm",
    "SKEL_R_Hand": "r_hand",
    "SKEL_L_Thigh": "l_thigh",
    "SKEL_L_Calf": "l_calf",
    "SKEL_L_Foot": "l_foot",
    "SKEL_R_Thigh": "r_thigh",
    "SKEL_R_Calf": "r_calf",
    "SKEL_R_Foot": "r_foot",
}


def gltf_to_rage(v: Sequence[float]) -> Tuple[float, float, float]:
    """Convert a point or normal from glTF Y-up (-Z forward) to RAGE Z-up (+Y forward)."""
    return (float(v[0]), -float(v[2]), float(v[1]))


@dataclass
class SkinnedPrimitive:
    name: str
    material: str
    pos: List[Tuple[float, float, float]] = field(default_factory=list)
    nrm: List[Tuple[float, float, float]] = field(default_factory=list)
    uv: List[Tuple[float, float]] = field(default_factory=list)
    joints: List[Tuple[int, int, int, int]] = field(default_factory=list)
    weights: List[Tuple[float, float, float, float]] = field(default_factory=list)
    tris: List[Tuple[int, int, int]] = field(default_factory=list)


@dataclass
class ParsedGlb:
    joint_names: List[str]
    joint_pivots_rage: Dict[str, Tuple[float, float, float]]
    primitives: List[SkinnedPrimitive]
    images: List[Tuple[str, bytes]]


def _read_accessor(doc: dict, bin_blob: bytes, acc_idx: int) -> List[Tuple]:
    acc = doc["accessors"][acc_idx]
    bv = doc["bufferViews"][acc["bufferView"]]
    fmt_char, comp_bytes = COMPONENT_FMT[acc["componentType"]]
    ncomp = TYPE_COUNT[acc["type"]]
    count = acc["count"]
    base = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride") or (comp_bytes * ncomp)
    normalized = bool(acc.get("normalized", False))
    norm_div = {
        5120: 127.0,
        5121: 255.0,
        5122: 32767.0,
        5123: 65535.0,
    }.get(acc["componentType"], 1.0)
    unpack_fmt = f"<{ncomp}{fmt_char}"
    out: List[Tuple] = []
    for i in range(count):
        vals = struct.unpack_from(unpack_fmt, bin_blob, base + i * stride)
        if normalized:
            vals = tuple(max(-1.0, v / norm_div) for v in vals)
        out.append(vals)
    return out


def _compute_world_translations(doc: dict) -> Dict[int, Tuple[float, float, float]]:
    nodes = doc.get("nodes", [])
    parents: Dict[int, int] = {}
    for idx, node in enumerate(nodes):
        for ch in node.get("children", []):
            parents[ch] = idx
    cache: Dict[int, Tuple[float, float, float]] = {}

    def world(idx: int) -> Tuple[float, float, float]:
        if idx in cache:
            return cache[idx]
        t = nodes[idx].get("translation", [0.0, 0.0, 0.0])
        tx, ty, tz = float(t[0]), float(t[1]), float(t[2])
        if idx in parents:
            px, py, pz = world(parents[idx])
            tx += px
            ty += py
            tz += pz
        cache[idx] = (tx, ty, tz)
        return cache[idx]

    for i in range(len(nodes)):
        world(i)
    return cache


def load_glb(path: Path) -> ParsedGlb:
    """Parse a glTF 2.0 `.glb` file into RAGE Z-up coordinates."""
    raw = Path(path).read_bytes()
    if len(raw) < 20 or raw[:4] != GLB_MAGIC:
        raise ValueError(f"{path}: not a glTF 2.0 binary (.glb)")
    version, total_len = struct.unpack_from("<II", raw, 4)
    if version != 2 or total_len > len(raw):
        raise ValueError(f"{path}: unsupported glTF version {version} or truncated file")

    off = 12
    doc = None
    bin_blob = b""
    while off + 8 <= total_len:
        clen, ctype = struct.unpack_from("<I4s", raw, off)
        payload = raw[off + 8:off + 8 + clen]
        off += 8 + clen
        if ctype == CHUNK_JSON:
            doc = json.loads(payload.decode("utf-8").rstrip("\x00 "))
        elif ctype == CHUNK_BIN:
            bin_blob = payload
    if doc is None:
        raise ValueError(f"{path}: missing JSON chunk")

    nodes = doc.get("nodes", [])
    world_gltf = _compute_world_translations(doc)
    joint_names: List[str] = []
    joint_pivots_rage: Dict[str, Tuple[float, float, float]] = {}
    skins = doc.get("skins", [])
    if skins:
        skin = skins[0]
        for j_node in skin.get("joints", []):
            jname = nodes[j_node].get("name") or f"joint_{j_node}"
            joint_names.append(jname)
            joint_pivots_rage[jname] = gltf_to_rage(world_gltf.get(j_node, (0.0, 0.0, 0.0)))

    materials = doc.get("materials", [])
    primitives: List[SkinnedPrimitive] = []
    for mi, mesh in enumerate(doc.get("meshes", [])):
        mname = mesh.get("name") or f"mesh_{mi}"
        for pi, prim in enumerate(mesh.get("primitives", [])):
            if prim.get("mode", 4) != 4:
                continue  # triangles only
            attrs = prim.get("attributes", {})
            if "POSITION" not in attrs:
                continue
            pos_raw = _read_accessor(doc, bin_blob, attrs["POSITION"])
            pos = [gltf_to_rage(p) for p in pos_raw]
            if "NORMAL" in attrs:
                nrm = [gltf_to_rage(n) for n in _read_accessor(doc, bin_blob, attrs["NORMAL"])]
            else:
                nrm = [(0.0, 1.0, 0.0)] * len(pos)
            if "TEXCOORD_0" in attrs:
                uv = [(float(u), float(v)) for u, v in _read_accessor(doc, bin_blob, attrs["TEXCOORD_0"])]
            else:
                uv = [(0.5, 0.5)] * len(pos)
            if "JOINTS_0" in attrs and "WEIGHTS_0" in attrs:
                j_raw = _read_accessor(doc, bin_blob, attrs["JOINTS_0"])
                w_raw = _read_accessor(doc, bin_blob, attrs["WEIGHTS_0"])
                joints = [(int(j[0]), int(j[1]), int(j[2]), int(j[3])) for j in j_raw]
                weights = [(float(w[0]), float(w[1]), float(w[2]), float(w[3])) for w in w_raw]
            else:
                joints = [(0, 0, 0, 0)] * len(pos)
                weights = [(1.0, 0.0, 0.0, 0.0)] * len(pos)

            if "indices" in prim:
                idx = [int(x[0]) for x in _read_accessor(doc, bin_blob, prim["indices"])]
            else:
                idx = list(range(len(pos)))
            tris = [(idx[k], idx[k + 1], idx[k + 2]) for k in range(0, len(idx) - 2, 3)]

            mat_idx = prim.get("material")
            mat_name = (
                materials[mat_idx].get("name") or f"mat_{mat_idx}"
                if mat_idx is not None and mat_idx < len(materials)
                else "default"
            )
            pname = mname if len(mesh.get("primitives", [])) == 1 else f"{mname}_{pi}"
            primitives.append(SkinnedPrimitive(pname, mat_name, pos, nrm, uv, joints, weights, tris))

    images: List[Tuple[str, bytes]] = []
    for ii, img in enumerate(doc.get("images", [])):
        bv_idx = img.get("bufferView")
        if bv_idx is not None:
            bv = doc["bufferViews"][bv_idx]
            off_b = bv.get("byteOffset", 0)
            blob = bin_blob[off_b:off_b + bv["byteLength"]]
            ext = ".png" if img.get("mimeType") == "image/png" else ".bin"
            images.append((img.get("name") or f"image_{ii}{ext}", blob))

    return ParsedGlb(joint_names, joint_pivots_rage, primitives, images)


def _dominant_joint(prim: SkinnedPrimitive, tri: Tuple[int, int, int]) -> int:
    totals: Dict[int, float] = {}
    for vi in tri:
        for j, w in zip(prim.joints[vi], prim.weights[vi]):
            if w > 0.0:
                totals[j] = totals.get(j, 0.0) + w
    if not totals:
        return 0
    return max(totals.items(), key=lambda kv: kv[1])[0]


def _part_id_for(prim_name: str, joint_name: str) -> Tuple[str, bool]:
    low = prim_name.lower()
    if "bandana" in low:
        return "bandana", True
    if "goatee" in low:
        return "goatee", True
    if low.startswith("optional_"):
        slug = "".join(c if c.isalnum() or c == "_" else "_" for c in low[len("optional_"):])
        return slug or "accessory", True
    if joint_name in JOINT_PART_MAP:
        return JOINT_PART_MAP[joint_name], False
    slug = "".join(c if c.isalnum() or c == "_" else "_" for c in joint_name.lower())
    return slug or "part", False


def _material_tag_for(part_id: str) -> str:
    if part_id in ("head", "l_upper_arm", "l_forearm", "l_hand", "r_upper_arm", "r_forearm", "r_hand"):
        return "yellow_skin"
    if part_id in ("torso", "pelvis"):
        return "blue_torso"
    if part_id in ("l_thigh", "l_calf", "l_foot", "r_thigh", "r_calf", "r_foot"):
        return "green_legs"
    if part_id == "bandana":
        return "red_bandana"
    if part_id == "goatee":
        return "dark_goatee"
    return "body"


def write_obj(
    out_path: Path,
    pos: Sequence[Tuple[float, float, float]],
    nrm: Sequence[Tuple[float, float, float]],
    uv: Sequence[Tuple[float, float]],
    tris: Sequence[Tuple[int, int, int]],
    material: str,
    tri_materials: Optional[Sequence[str]] = None,
) -> None:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    lines = [f"# VISE stream-ped bone part ({out_path.stem})"]
    for x, y, z in pos:
        lines.append(f"v {x:.6f} {y:.6f} {z:.6f}")
    for u, v in uv:
        lines.append(f"vt {u:.6f} {v:.6f}")
    for nx, ny, nz in nrm:
        L = math.sqrt(nx * nx + ny * ny + nz * nz) or 1.0
        lines.append(f"vn {nx / L:.6f} {ny / L:.6f} {nz / L:.6f}")
    cur_mat: Optional[str] = None
    for idx_t, (a, b, c) in enumerate(tris):
        mat = tri_materials[idx_t] if tri_materials is not None else material
        if mat != cur_mat:
            lines.append(f"usemtl {mat}")
            cur_mat = mat
        ia, ib, ic = a + 1, b + 1, c + 1
        lines.append(f"f {ia}/{ia}/{ia} {ib}/{ib}/{ib} {ic}/{ic}/{ic}")
    out_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def split_glb_to_parts(
    glb_path: Path,
    out_dir: Path,
    model_prefix: str = "custom_ped",
    include_optional: bool = True,
) -> dict:
    """Split a skinned `.glb` into local-origin per-bone `.obj` parts + manifest."""
    parsed = load_glb(glb_path)
    out_dir.mkdir(parents=True, exist_ok=True)

    # Group triangles by (part_id, joint_name, optional_flag).
    buckets: Dict[str, dict] = {}
    for prim in parsed.primitives:
        for tri in prim.tris:
            j_idx = _dominant_joint(prim, tri)
            j_name = (
                parsed.joint_names[j_idx]
                if 0 <= j_idx < len(parsed.joint_names)
                else "SKEL_Pelvis"
            )
            part_id, is_opt = _part_id_for(prim.name, j_name)
            if is_opt and not include_optional:
                continue
            b = buckets.setdefault(
                part_id,
                {
                    "part_id": part_id,
                    "bone_name": j_name,
                    "optional": is_opt,
                    "pivot": parsed.joint_pivots_rage.get(j_name, (0.0, 0.0, 0.0)),
                    "pos": [],
                    "nrm": [],
                    "uv": [],
                    "tris": [],
                    "tri_mats": [],
                },
            )
            px, py, pz = b["pivot"]
            base = len(b["pos"])
            for vi in tri:
                vx, vy, vz = prim.pos[vi]
                b["pos"].append((vx - px, vy - py, vz - pz))
                b["nrm"].append(prim.nrm[vi])
                b["uv"].append(prim.uv[vi])
            b["tris"].append((base, base + 1, base + 2))
            explicit_mat = prim.material if prim.material not in ("default", "roblox_plastic", "") else _material_tag_for(part_id)
            b["tri_mats"].append(explicit_mat)

    # Ped root Z-center sits roughly at pelvis height (~0.90m above soles).
    pelvis = parsed.joint_pivots_rage.get("SKEL_Pelvis", (0.0, 0.0, 0.90))
    root_z = pelvis[2]

    parts_meta = []
    for part_id, b in sorted(buckets.items()):
        model_name = f"{model_prefix}_{part_id}"
        obj_file = out_dir / f"{model_name}.obj"
        mat_tag = _material_tag_for(part_id)
        write_obj(obj_file, b["pos"], b["nrm"], b["uv"], b["tris"], mat_tag, b["tri_mats"])
        xs = [p[0] for p in b["pos"]]
        ys = [p[1] for p in b["pos"]]
        zs = [p[2] for p in b["pos"]]
        px, py, pz = b["pivot"]
        parts_meta.append(
            {
                "id": part_id,
                "model": model_name,
                "bone_name": b["bone_name"],
                "optional": b["optional"],
                "material": mat_tag,
                "obj": obj_file.name,
                "vertices": len(b["pos"]),
                "triangles": len(b["tris"]),
                "side": round(px, 4),
                "forward": round(py, 4),
                "height": round(pz - root_z, 4),
                "bounds_min": [round(min(xs), 4), round(min(ys), 4), round(min(zs), 4)],
                "bounds_max": [round(max(xs), 4), round(max(ys), 4), round(max(zs), 4)],
            }
        )

    extracted_images = []
    for img_name, blob in parsed.images:
        img_out = out_dir / img_name
        img_out.write_bytes(blob)
        extracted_images.append(img_out.name)

    manifest = {
        "schema": "vise.ped_rig.v1",
        "prefix": model_prefix,
        "source_glb": os.path.basename(str(glb_path)),
        "joints": parsed.joint_names,
        "parts": parts_meta,
        "images": extracted_images,
    }
    (out_dir / "rig_manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    return manifest


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--glb", required=True, help="Input skinned glTF 2.0 .glb file")
    ap.add_argument("--out", required=True, help="Output folder for per-bone .obj parts and rig_manifest.json")
    ap.add_argument("--prefix", default="custom_ped", help="Model name prefix for generated parts")
    ap.add_argument("--no-optional", action="store_true", help="Exclude OPTIONAL_* accessory meshes")
    args = ap.parse_args()
    manifest = split_glb_to_parts(
        Path(args.glb),
        Path(args.out),
        model_prefix=args.prefix,
        include_optional=not args.no_optional,
    )
    print(f"Split {args.glb} into {len(manifest['parts'])} bone parts under {args.out}")


if __name__ == "__main__":
    main()
