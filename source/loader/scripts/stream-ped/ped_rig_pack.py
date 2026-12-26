"""One-command VISE modular ped-rig package builder (`ped_rig_pack.py`).

Takes either a built-in procedural preset (`--preset roblox_jason`) or any
rigged glTF 2.0 `.glb` (`--glb character.glb`) plus a donor prop drawable and
archetype extracted from your own GTA VI installation (`--donor-dr`,
`--donor-typ`), and emits a ready-to-drop VISE one-folder mod package:

    <out>/<id>/
      vise.mod.json
      ped_rig.json
      scripts/main.luau
      stream/addon/<id>_<part>.zdr
      stream/addon/<id>_<part>.ztyp
      textures/<id>_atlas.png          (when embedded in GLB)

Usage:
    python scripts/stream-ped/ped_rig_pack.py \\
      --preset roblox_jason --id roblox_jason \\
      --donor-dr Prop_Am_Camera_Action_01a.#dr \\
      --donor-typ am_electronics.#typ \\
      --out <runner>/packages
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
from pathlib import Path
from typing import Dict, List, Optional, Tuple

_THIS_DIR = os.path.dirname(os.path.abspath(__file__))
_STREAM_PROP_DIR = os.path.normpath(os.path.join(_THIS_DIR, "..", "stream-prop"))
for p in (_THIS_DIR, _STREAM_PROP_DIR):
    if p not in sys.path:
        sys.path.insert(0, p)

import drawable_write  # noqa: E402
import glb_split  # noqa: E402
import map_types  # noqa: E402
import roblox_jason_preset  # noqa: E402
import rsc8  # noqa: E402
import zdr  # noqa: E402
from mesh import read_obj  # noqa: E402

DEFAULT_MODEL = "prop_am_camera_action_01a"
DEFAULT_DR_FLAGS = (0x00005DAB, 0x00011D71)
DEFAULT_TYP_FLAGS = (0x000B0000, 0x00000003)
PALETTE_SHADER = 3
PALETTE_SIDE = 5

# Default palette swatches on the action-camera 5x5 color chart (column, row from docs/custom-props.md).
BUMP_TEX = 0x1E77BF4C
TINT_PALETTE_TEX = 0x2C8D7182

DEFAULT_PALETTE: Dict[str, Tuple[int, int]] = {
    "yellow_skin": (0, 4),   # bright yellow
    "blue_torso": (3, 2),    # vibrant blue
    "green_legs": (2, 2),    # bright green
    "red_bandana": (4, 4),   # vibrant red
    "face_black": (4, 1),    # near black (eyes & smile)
    "dark_goatee": (0, 3),   # dark charcoal
    "white_accent": (2, 4),  # crisp white (eye sparkle)
    "body": (0, 4),
}

ID_RE = re.compile(r"^[a-z0-9_]{1,48}$")


def _parse_flags(text: str) -> Tuple[int, int]:
    a, b = (int(x.strip(), 0) for x in text.split(","))
    return a, b


def _generate_main_luau(pkg_id: str, manifest: dict, target_models: Optional[List[str]], toggle_key: str) -> str:
    lines = [
        f"-- Auto-generated VISE modular ped rig package: {pkg_id}",
        'local BodyRig = require("body_rig")',
        "",
        "local rig = BodyRig.new({",
        f'    id = "{pkg_id}",',
    ]
    if target_models:
        targets_lua = ", ".join(f'"{t}"' for t in target_models)
        lines.append(f"    target_models = {{ {targets_lua} }},")
    lines += [
        '    hide_mode = "alpha",',
        "    min_worn_to_hide = 4,",
        "    suspend_in_cutscene = true,",
        "    start_wait = 2,",
        "    parts = {",
    ]
    for p in manifest["parts"]:
        if p["id"] == "goatee":
            continue
        opt_str = "true" if p["optional"] else "false"
        lines.append(
            f'        {{ id = "{p["id"]}", bone_name = "{p["bone_name"]}", '
            f'models = {{ "{p["model"]}" }}, '
            f'side = {p["side"]}, forward = {p["forward"]}, height = {p["height"]}, '
            f"optional = {opt_str} }},"
        )
    lines += [
        "    },",
        "    log = function(line: string)",
        "        vise.log(line)",
        "    end,",
        "})",
        "",
        "vise.on_tick(function(dt: number)",
        f'    if vise.input.just_pressed("{toggle_key}") then',
        "        local on = rig:toggle()",
        f'        vise.log("[{pkg_id}] rig " .. (if on then "ON" else "OFF"))',
        "    end",
        "    rig:update(dt)",
        "end)",
        "",
        "vise.on_unload(function(reason: string?)",
        "    rig:remove(reason)",
        "end)",
        "",
    ]
    return "\n".join(lines)


def pack_ped_rig(
    out_root: Path,
    pkg_id: str,
    display_name: str,
    glb_path: Optional[Path] = None,
    preset: Optional[str] = None,
    donor_dr_path: Optional[Path] = None,
    donor_typ_path: Optional[Path] = None,
    dr_flags: Tuple[int, int] = DEFAULT_DR_FLAGS,
    typ_flags: Tuple[int, int] = DEFAULT_TYP_FLAGS,
    donor_model: str = DEFAULT_MODEL,
    shader: int = 0,
    use_palette: bool = False,
    target_models: Optional[List[str]] = None,
    toggle_key: str = "F9",
    include_optional: bool = True,
) -> Path:
    """Build a VISE one-folder ped-rig package (and `.zdr`/`.ztyp` when donors are provided)."""
    if not ID_RE.match(pkg_id):
        raise ValueError(f"invalid package id {pkg_id!r}: use 1..48 lowercase [a-z0-9_]")
    if (glb_path is None) == (preset is None):
        raise ValueError("specify exactly one of glb_path or preset")

    pkg_dir = Path(out_root) / pkg_id
    scripts_dir = pkg_dir / "scripts"
    addon_dir = pkg_dir / "stream" / "addon"
    tex_dir = pkg_dir / "textures"
    work_parts_dir = pkg_dir / "source_parts"
    scripts_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="vise_ped_pack_") as tmp:
        tmp_path = Path(tmp)
        actual_glb = glb_path
        if preset is not None:
            if preset != "roblox_jason":
                raise ValueError(f"unknown preset {preset!r} (available: roblox_jason)")
            actual_glb, atlas_png = roblox_jason_preset.generate(tmp_path)
            tex_dir.mkdir(parents=True, exist_ok=True)
            (tex_dir / f"{pkg_id}_atlas.png").write_bytes(atlas_png.read_bytes())

        assert actual_glb is not None
        manifest = glb_split.split_glb_to_parts(
            actual_glb,
            work_parts_dir,
            model_prefix=pkg_id,
            include_optional=include_optional,
        )
        for img_name in manifest.get("images", []):
            src_img = work_parts_dir / img_name
            if src_img.exists():
                tex_dir.mkdir(parents=True, exist_ok=True)
                (tex_dir / f"{pkg_id}_{img_name}").write_bytes(src_img.read_bytes())

    # Optional donor-clone build of stream/addon/<part>.zdr + <part>.ztyp
    built_models: List[str] = []
    if donor_dr_path is not None and donor_typ_path is not None:
        addon_dir.mkdir(parents=True, exist_ok=True)
        donor_dr = Path(donor_dr_path).read_bytes()
        donor_typ = Path(donor_typ_path).read_bytes()
        dr_obj = zdr.Drawable(zdr.Resource(donor_dr, dr_flags[0] & rsc8.SYSTEM_SIZE_MASK))
        target_shader = shader
        if use_palette and len(dr_obj.shader_names) > PALETTE_SHADER:
            for model in dr_obj.lods[0] or []:
                for sh in model.shaders:
                    if sh != PALETTE_SHADER and sh < len(dr_obj.shader_names) and dr_obj.shader_names[sh] == dr_obj.shader_names[PALETTE_SHADER]:
                        target_shader = sh
                        break

        palette_uvs: Dict[str, Tuple[float, float]] = {
            name: ((col + 0.5) / PALETTE_SIDE, (row + 0.5) / PALETTE_SIDE)
            for name, (col, row) in DEFAULT_PALETTE.items()
        }
        for part in manifest["parts"]:
            obj_path = work_parts_dir / part["obj"]
            model_name = part["model"]
            if use_palette:
                mesh = read_obj(str(obj_path), palette_uvs)
            else:
                mesh = read_obj(str(obj_path))
            out_zdr = drawable_write.transplant(
                donor_dr,
                dr_flags[0],
                dr_flags[1],
                [[(target_shader, mesh)]],
                target_shader,
                [8.0, 16.0, 32.0, 9998.0],
            )
            if use_palette and len(dr_obj.shader_names) > PALETTE_SHADER:
                out_zdr = drawable_write.share_textures(
                    out_zdr,
                    PALETTE_SHADER,
                    target_shader,
                    (drawable_write.DIFFUSE_TEX, drawable_write.SPECULAR_TEX, BUMP_TEX, TINT_PALETTE_TEX),
                )
            out_ztyp = map_types.resource(
                map_types.make(donor_typ, donor_model, model_name),
                typ_flags[0],
                typ_flags[1],
            )
            (addon_dir / f"{model_name}.zdr").write_bytes(out_zdr)
            (addon_dir / f"{model_name}.ztyp").write_bytes(out_ztyp)
            built_models.append(model_name)

    manifest["built_models"] = built_models
    (pkg_dir / "ped_rig.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")

    (scripts_dir / "main.luau").write_text(
        _generate_main_luau(pkg_id, manifest, target_models, toggle_key),
        encoding="utf-8",
    )

    mod_json = {
        "schema": "vise.mod.v1",
        "id": pkg_id,
        "name": display_name,
        "version": "1.0.0",
        "entry": "scripts/main.luau",
        "load_order": 0,
    }
    (pkg_dir / "vise.mod.json").write_text(json.dumps(mod_json, indent=2) + "\n", encoding="utf-8")
    return pkg_dir


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--preset", choices=["roblox_jason"], help="Use a built-in procedural character preset")
    ap.add_argument("--glb", help="Path to a rigged glTF 2.0 .glb file")
    ap.add_argument("--id", default="roblox_jason", help="Package id ([a-z0-9_], default: roblox_jason)")
    ap.add_argument("--name", default="Roblox Jason", help="Display name written into vise.mod.json")
    ap.add_argument("--out", required=True, help="Output packages directory (e.g. <runner>/packages)")
    ap.add_argument("--donor-dr", help="Donor drawable extracted by OpenRAGE (to emit .zdr files)")
    ap.add_argument("--donor-typ", help="Donor archetype extracted by OpenRAGE (to emit .ztyp files)")
    ap.add_argument("--dr-flags", type=_parse_flags, default=DEFAULT_DR_FLAGS, help="Donor .#dr flags (sys,gfx)")
    ap.add_argument("--typ-flags", type=_parse_flags, default=DEFAULT_TYP_FLAGS, help="Donor .#typ flags (sys,gfx)")
    ap.add_argument("--donor-model", default=DEFAULT_MODEL, help=f"Donor model name (default: {DEFAULT_MODEL})")
    ap.add_argument("--shader", type=int, default=0, help="Donor shader index (default: 0)")
    ap.add_argument("--palette", action="store_true", help="Map parts to the donor 5x5 color chart")
    ap.add_argument("--target", action="append", help="Target ped model name(s) (default: player_jason)")
    ap.add_argument("--toggle-key", default="F9", help="Hotkey to toggle rig on/off (default: F9)")
    ap.add_argument("--no-optional", action="store_true", help="Omit OPTIONAL_* accessories (e.g. bandana/goatee)")
    args = ap.parse_args()

    pkg_dir = pack_ped_rig(
        out_root=Path(args.out),
        pkg_id=args.id,
        display_name=args.name,
        glb_path=Path(args.glb) if args.glb else None,
        preset=args.preset,
        donor_dr_path=Path(args.donor_dr) if args.donor_dr else None,
        donor_typ_path=Path(args.donor_typ) if args.donor_typ else None,
        dr_flags=args.dr_flags,
        typ_flags=args.typ_flags,
        donor_model=args.donor_model,
        shader=args.shader,
        use_palette=args.palette,
        target_models=args.target,
        toggle_key=args.toggle_key,
        include_optional=not args.no_optional,
    )
    print(f"Packed VISE ped rig package -> {pkg_dir}")


if __name__ == "__main__":
    main()
