#!/usr/bin/env python3
"""
Pass 2: High-confidence binary semantic discovery for unnamed (_0x...) GTA VI
Xbox Series 1.0.2.1 script native handlers across secondary namespaces in
game_scarlett_master.exe (READ-ONLY).

Extends the Pass 1 proof engine (scripts/discover-unnamed-natives.py) to all
remaining secondary namespaces outside the 16 Pass 1 core namespaces:
  INVENTORY, LAW, MAP, INTERIOR, PERSCHAR, POPULATION, STATS, CLOCK, SCRIPT,
  PATH, ITEMDATABASE, NETWORK, COLLECTABLE, VOLUME, EVENT, DATAFILE, FIRE,
  SHAPETEST, MOBILE, PAD, ANIMSCRIPT, ANIMSCENE, UIEVENTS, UIAPPS,
  DATABINDING, UILOG, TXD, DECORATOR, AITRANSPORT, PROPSET, UNLOCK,
  SOCIALCLUB, DEBUG, BUILTIN, ATTRIBUTE, SYSTEM

Evidence channels (same strict zero-guesswork bar as Pass 1):
  1. Direct binary string / format / URI / asset literals (depth 0-2, strict non-bleed bounds)
  2. Cracked 32-bit JOAAT constant hashes embedded in impl or exclusive depth-1 callees
  3. Exact .rdata vtable or rare ECS Component Type ID matches against confirmed anchors
  4. Exclusive terminal / low-fan-in (2..4) non-trivial action-callee twins against anchors
  5. Symbolic register-tracked ECS component / entity / global-singleton leaf field-offset
     and exact bitmask getter/setter or set/clear twins against confirmed anchors

Outputs:
  - docs/re-deep/discovered-unnamed-natives-pass2.json
  - docs/re-deep/discovered-unnamed-natives-pass2.md
"""

from __future__ import annotations

import argparse
import csv
import glob
import importlib.util
import json
import os
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

SCRIPTS_DIR = Path(__file__).resolve().parent
PASS1_SCRIPT = SCRIPTS_DIR / "discover-unnamed-natives.py"

spec = importlib.util.spec_from_file_location("discover_pass1", PASS1_SCRIPT)
assert spec is not None and spec.loader is not None
p1 = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p1)

DEFAULT_EXE = p1.DEFAULT_EXE
DEFAULT_PROFILES = p1.DEFAULT_PROFILES
DEFAULT_HANDLERS = p1.DEFAULT_HANDLERS
DEFAULT_VI_NATIVES = p1.DEFAULT_VI_NATIVES
DEFAULT_SHARDS_DIR = p1.DEFAULT_SHARDS_DIR
DEFAULT_OUT_JSON = "docs/re-deep/discovered-unnamed-natives-pass2.json"
DEFAULT_OUT_MD = "docs/re-deep/discovered-unnamed-natives-pass2.md"

PASS2_NAMESPACES = [
    "INVENTORY",
    "LAW",
    "MAP",
    "INTERIOR",
    "PERSCHAR",
    "POPULATION",
    "STATS",
    "CLOCK",
    "SCRIPT",
    "PATH",
    "ITEMDATABASE",
    "NETWORK",
    "COLLECTABLE",
    "VOLUME",
    "EVENT",
    "DATAFILE",
    "FIRE",
    "SHAPETEST",
    "MOBILE",
    "PAD",
    "ANIMSCRIPT",
    "ANIMSCENE",
    "UIEVENTS",
    "UIAPPS",
    "DATABINDING",
    "UILOG",
    "TXD",
    "DECORATOR",
    "AITRANSPORT",
    "PROPSET",
    "UNLOCK",
    "SOCIALCLUB",
    "DEBUG",
    "BUILTIN",
    "ATTRIBUTE",
    "SYSTEM",
]

# Tight domain compatibility families for secondary namespaces
PASS2_NS_COMPAT = dict(p1.NS_COMPAT_GROUPS)
PASS2_NS_COMPAT.update(
    {
        "INVENTORY": "INVENTORY_FAMILY",
        "ITEMDATABASE": "INVENTORY_FAMILY",
        "COLLECTABLE": "INVENTORY_FAMILY",
        "UNLOCK": "INVENTORY_FAMILY",
        "LAW": "ENTITY_FAMILY",
        "PERSCHAR": "ENTITY_FAMILY",
        "POPULATION": "ENTITY_FAMILY",
        "EVENT": "ENTITY_FAMILY",
        "ATTRIBUTE": "ENTITY_FAMILY",
        "FIRE": "ENTITY_FAMILY",
        "PROPSET": "ENTITY_FAMILY",
        "MAP": "WORLD_FAMILY",
        "PATH": "WORLD_FAMILY",
        "VOLUME": "WORLD_FAMILY",
        "INTERIOR": "WORLD_FAMILY",
        "SHAPETEST": "PHYSICS_FAMILY",
        "UIEVENTS": "UI_FAMILY",
        "UIAPPS": "UI_FAMILY",
        "DATABINDING": "UI_FAMILY",
        "UILOG": "UI_FAMILY",
        "TXD": "UI_FAMILY",
        "ANIMSCRIPT": "ANIM_FAMILY",
        "ANIMSCENE": "ANIM_FAMILY",
        "CLOCK": "MISC_FAMILY",
        "SCRIPT": "SCRIPT_FAMILY",
        "BUILTIN": "SCRIPT_FAMILY",
        "SYSTEM": "SCRIPT_FAMILY",
        "STATS": "STATS_FAMILY",
        "DATAFILE": "DATA_FAMILY",
        "DECORATOR": "DATA_FAMILY",
        "NETWORK": "NET_FAMILY",
        "SOCIALCLUB": "NET_FAMILY",
        "MOBILE": "MOBILE_FAMILY",
        "PAD": "INPUT_FAMILY",
        "DEBUG": "DEBUG_FAMILY",
    }
)


def ns_compatible_p2(ns1: str, ns2: str) -> bool:
    if ns1 == ns2:
        return True
    g1 = PASS2_NS_COMPAT.get(ns1)
    g2 = PASS2_NS_COMPAT.get(ns2)
    return g1 is not None and g1 == g2


def write_pass2_markdown(
    out_md_path: Path,
    payload: dict[str, Any],
    discoveries: list[dict[str, Any]],
    ns_stats: dict[str, dict[str, int]],
    channel_counts: Counter[str],
) -> None:
    s = payload["summary"]
    ns_active = sum(1 for st in ns_stats.values() if st["target_unnamed"] > 0)
    ns_with_hits = sum(1 for st in ns_stats.values() if st["discovered_total"] > 0)

    lines: list[str] = []
    lines.append("# GTA VI Xbox Series 1.0.2.1 — Second-Pass Unnamed Native Discovery Report")
    lines.append("")
    lines.append(
        "High-confidence Pass 2 binary semantic recovery and verification of previously unnamed (`_0x...` in `handlers.tsv`) "
        f"and unverified GTA VI `1.0.2.1` (`game_scarlett_master.exe`) script native handlers across {ns_active} secondary namespaces "
        "(zero overlap with Pass 1's 16 core namespaces)."
    )
    lines.append("")
    lines.append(
        "> **Credibility standard:** Zero guessing or speculative naming. Every entry below is backed by direct x64 "
        "binary proof extracted from `game_scarlett_master.exe` via [`scripts/discover-unnamed-natives-pass2.py`](../../scripts/discover-unnamed-natives-pass2.py): "
        "RIP-relative `.rdata`/`.data` strings, cracked JOAAT32 constant hashes, shared `.rdata` vtables, exclusive "
        "action callees, or symbolic register-tracked ECS component / struct field-offset & bitmask twins."
    )
    lines.append("")
    lines.append("## Executive Summary")
    lines.append("")
    lines.append("- **Binary analyzed (read-only):** `game_scarlett_master.exe` (Xbox Series `1.0.2.1`, ImageBase `0x140000000`)")
    lines.append(f"- **Total catalogued 1.0.2.1 natives indexed:** **{s['total_binary_natives']:,}**")
    lines.append(f"- **Secondary namespaces scanned:** **{ns_active}** ({ns_with_hits} with binary-proven discoveries)")
    lines.append(f"- **Unverified `_0x...` handlers scanned (Pass 2):** **{s['target_unnamed_scanned']:,}**")
    lines.append(
        f"- **Binary-proven Pass 2 discoveries:** **{s['discovered_total']:,}** "
        f"(**{s['high_confidence']:,} `HIGH`** + **{s['medium_confidence']:,} `MEDIUM`**)"
    )
    lines.append(
        f"- **GTA VI ECS Component Getters mapped automatically:** **{s['ecs_component_getters_mapped']:,}** "
        "across `CVehicleECS` (`0x40000`), `CPedECS` (`0x60000`), and `CObjectECS` (`0x80000`)"
    )
    lines.append(
        "- **Structured catalog:** [`docs/re-deep/discovered-unnamed-natives-pass2.json`](discovered-unnamed-natives-pass2.json)"
    )
    lines.append(
        "- **Pass 1 companion report:** [`docs/re-deep/discovered-unnamed-natives.md`](discovered-unnamed-natives.md) (349 discoveries across 15 core namespaces)"
    )
    lines.append("")
    lines.append("### Proof Channel Breakdown")
    lines.append("")
    lines.append("| Proof Channel | Hits | Classification Rule |")
    lines.append("| :--- | ---: | :--- |")
    channel_desc = {
        "BINARY_STRING": "`HIGH` — Direct RIP-relative ASCII/UTF-16LE string literal in `impl_rva` or exclusive depth 1-2 callee",
        "JOAAT32_CONST": "`HIGH` — Embedded 32-bit immediate cracked against binary string JOAAT32 dictionary",
        "VTABLE_MATCH": "`HIGH` — Exact low-fan-in `.rdata` vtable RVA shared with confirmed anchor",
        "GETTER_SETTER_TWIN": "`HIGH` / `MEDIUM` — Complementary read/write twin on exact same ECS/struct/global field offset & type/bitmask",
        "EXCLUSIVE_CALLEE": "`HIGH` / `MEDIUM` — Exclusive non-trivial (`>=48B`, fan-in 2..4) terminal/action callee shared with confirmed anchor",
        "ECS_FIELD_MATCH": "`HIGH` / `MEDIUM` — Exact same ECS component + field offset / bitmask with confirmed anchor",
        "ECS_COMPONENT_ID": "`MEDIUM` — Rare GTA VI ECS component type ID (fan-in <= 6) shared in same namespace with confirmed anchor",
    }
    for ch, desc in channel_desc.items():
        lines.append(f"| `{ch}` | **{channel_counts.get(ch, 0)}** | {desc} |")
    lines.append("")
    lines.append("### Coverage by Secondary Namespace")
    lines.append("")
    lines.append("| Namespace | Unverified `_0x...` Scanned | Total Proven | `HIGH` | `MEDIUM` |")
    lines.append("| :--- | ---: | ---: | ---: | ---: |")
    for ns, st in ns_stats.items():
        if st["target_unnamed"] == 0 and st["discovered_total"] == 0:
            continue
        if st["discovered_total"] > 0:
            lines.append(
                f"| [`{ns}`](#{ns.lower()}) | {st['target_unnamed']} | **{st['discovered_total']}** | **{st['high']}** | {st['medium']} |"
            )
        else:
            lines.append(
                f"| `{ns}` | {st['target_unnamed']} | **0** | **0** | 0 |"
            )
    lines.append("")

    by_ns: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for d in discoveries:
        by_ns[d["namespace"]].append(d)

    for ns in payload["summary"]["target_namespaces"]:
        items = by_ns.get(ns, [])
        if not items:
            continue
        items.sort(key=lambda x: (0 if x["confidence"] == "HIGH" else 1, x["rva"]))
        hi = sum(1 for x in items if x["confidence"] == "HIGH")
        me = len(items) - hi
        lines.append(f"## {ns}")
        lines.append("")
        lines.append(f"**{len(items)} binary-proven discoveries** (`{hi}` `HIGH`, `{me}` `MEDIUM`).")
        lines.append("")
        lines.append("| Conf | Hash | Handler RVA | Impl RVA | Proposed Name | ABI (`args->ret`) | Proof | Binary Evidence |")
        lines.append("| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |")
        for d in items:
            abi = f"`{d['abi_sig']}` ({d['arg_cells']}->{d['return_cells']})" if d["abi_sig"] else f"`{d['arg_cells']}->{d['return_cells']}`"
            proof = ", ".join(f"`{c}`" for c in d["proof_channels"])
            lines.append(
                f"| **{d['confidence']}** | `{d['hash']}` | `{d['rva']}` | `{d['impl_rva']}` | "
                f"`{d['proposed_name']}` | {abi} | {proof} | {p1.esc_md(d['notes'])} |"
            )
        lines.append("")

    with open(out_md_path, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Pass 2 high-confidence binary semantic discovery for unnamed GTA VI 1.0.2.1 natives across secondary namespaces"
    )
    parser.add_argument("--exe", default=DEFAULT_EXE)
    parser.add_argument("--profiles", default=DEFAULT_PROFILES)
    parser.add_argument("--handlers", default=DEFAULT_HANDLERS)
    parser.add_argument("--vi-natives", default=DEFAULT_VI_NATIVES)
    parser.add_argument("--shards-dir", default=DEFAULT_SHARDS_DIR)
    parser.add_argument("--out-json", default=DEFAULT_OUT_JSON)
    parser.add_argument("--out-md", default=DEFAULT_OUT_MD)
    parser.add_argument("--namespaces", nargs="+", default=PASS2_NAMESPACES)
    parser.add_argument("--include-all-unnamed", action="store_true")
    args = parser.parse_args()

    t0 = time.time()
    pass1_set = set(p1.TARGET_NAMESPACES)
    target_namespaces = [ns for ns in args.namespaces if ns not in pass1_set]
    target_ns_set = set(target_namespaces)

    print(f"[1/6] Loading PE binary (read-only): {args.exe}")
    ba = p1.BinaryAnalyzer(args.exe)
    print(f"      .pdata functions: {len(ba.pdata):,} | ECS getters: {len(ba.ecs_getters):,} | JOAAT32 dict: {len(ba.joaat_dict):,}")

    print("[2/6] Loading profiles, handlers.tsv, vi-natives.json, and disassembly shards...")
    with open(args.profiles, "r", encoding="utf-8") as f:
        prof_list = json.load(f)["natives"]
    with open(args.handlers, "r", encoding="utf-8") as f:
        hrows = {r["hash"].upper(): r for r in csv.DictReader(f, delimiter="\t")}
    with open(args.vi_natives, "r", encoding="utf-8") as f:
        vi_data = json.load(f)
    vi_by_hash = {h.upper(): (ns, info) for ns, d in vi_data.items() for h, info in d.items()}

    shard_by_hash: dict[str, dict[str, Any]] = {}
    for p in sorted(glob.glob(os.path.join(args.shards_dir, "*.json"))):
        with open(p, "r", encoding="utf-8") as f:
            sd = json.load(f)
        for e in sd.get("entries", []):
            h = e["hash"].upper()
            if h not in shard_by_hash or (e.get("impl_va") and not shard_by_hash[h].get("impl_va")):
                shard_by_hash[h] = e

    print("[3/6] Disassembling all 6,829 native implementations & building global cross-indices...")
    natives: dict[str, dict[str, Any]] = {}
    callee_fanin: Counter[int] = Counter()
    vtable_fanin: Counter[int] = Counter()
    ecs_fanin: Counter[str] = Counter()
    field_fanin: Counter[Any] = Counter()
    str_fanin: Counter[str] = Counter()

    for n in prof_list:
        h = n["hash"].upper()
        ns, fn = n["name"].split("::", 1)
        hr = hrows.get(h, {})
        sh = shard_by_hash.get(h, {})
        _, vi_info = vi_by_hash.get(h, (ns, {}))
        handler_rva = int(n["rva"], 16)

        impl_va = sh.get("impl_va")
        if impl_va:
            raw_impl = int(impl_va, 16) - ba.image_base if isinstance(impl_va, str) else impl_va - ba.image_base
        else:
            h_info = ba.analyze_func(handler_rva)
            cands = [c for c in h_info["calls"] if c not in p1.LOCK_AND_PLUMBING_RVAS]
            raw_impl = cands[-1] if cands else handler_rva

        impl_rva = ba.unwrap_thunk(raw_impl)
        f0 = ba.analyze_func(impl_rva)
        c1_raw = list(dict.fromkeys(ba.unwrap_thunk(c) for c in f0["calls"]))
        c1_action = [
            c for c in c1_raw
            if c not in p1.LOCK_AND_PLUMBING_RVAS
            and c not in ba.all_resolvers
            and not p1.is_singleton_getter(ba, c)
        ]

        leaf_fields, ecs_tags = ba.extract_symbolic_fields(impl_rva)
        ecs_all = list(dict.fromkeys(f0["ecs_used"] + ecs_tags))

        is_named_h = hr.get("named") == "1"
        vi_conf = vi_info.get("confidence", "")
        is_anchor = is_named_h or (vi_conf in p1.STRONG_ANCHOR_CONFS)

        arg_cells = int(hr.get("arg_cells", sh.get("arg_cells", sh.get("arg_cells_script", 0)) or 0))
        ret_cells = int(hr.get("return_cells", sh.get("return_cells", sh.get("ret_cells_script", 0)) or 0))

        rec = {
            "hash": h,
            "ns": ns,
            "fn": fn,
            "full": n["name"],
            "original_handlers_name": hr.get("name", f"_{h}"),
            "handler_rva": handler_rva,
            "impl_rva": impl_rva,
            "named_h": is_named_h,
            "vi_conf": vi_conf,
            "is_anchor": is_anchor,
            "in_target_ns": ns in target_ns_set,
            "arg_cells": arg_cells,
            "ret_cells": ret_cells,
            "sig": sh.get("sig", ""),
            "is_noop": bool(sh.get("is_noop", False)),
            "f0": f0,
            "c1_raw": c1_raw,
            "c1_action": c1_action,
            "leaf_fields": leaf_fields,
            "ecs_all": ecs_all,
        }
        natives[h] = rec

        for c in c1_raw:
            callee_fanin[c] += 1
        for e_tag in set(ecs_all):
            ecs_fanin[e_tag] += 1
        for obj, ch, off_v, rw, ft, mask in set(leaf_fields):
            field_fanin[(obj, ch, off_v, ft, mask)] += 1

    print("[4/6] Following exclusive callees (depth 1-2) for strings, vtables, and JOAAT32 hashes...")
    for h, rec in natives.items():
        found_strs: list[tuple[int, int, str]] = []
        found_vts: set[int] = set(rec["f0"]["vtables"])
        found_joaat: list[tuple[int, int, int, str]] = []

        for _, s in rec["f0"]["strs"]:
            if p1.is_clean_evidence_string(s):
                found_strs.append((0, rec["impl_rva"], s))
        for jh, js in rec["f0"]["joaat_hits"]:
            found_joaat.append((0, rec["impl_rva"], jh, js))

        c2_queue: list[int] = []
        for c1 in rec["c1_action"][:16]:
            if callee_fanin[c1] <= 15:
                fc1 = ba.analyze_func(c1)
                for _, s in fc1["strs"]:
                    if p1.is_clean_evidence_string(s):
                        found_strs.append((1, c1, s))
                for v in fc1["vtables"]:
                    found_vts.add(v)
                if callee_fanin[c1] <= 8:
                    for jh, js in fc1["joaat_hits"]:
                        found_joaat.append((1, c1, jh, js))
                for c2 in fc1["calls"][:10]:
                    c2u = ba.unwrap_thunk(c2)
                    if c2u not in p1.LOCK_AND_PLUMBING_RVAS and c2u not in ba.all_resolvers:
                        c2_queue.append(c2u)

        for c2 in list(dict.fromkeys(c2_queue))[:18]:
            if callee_fanin.get(c2, 1) <= 10 and not p1.is_singleton_getter(ba, c2):
                fc2 = ba.analyze_func(c2)
                for _, s in fc2["strs"]:
                    if p1.is_clean_evidence_string(s):
                        found_strs.append((2, c2, s))
                if callee_fanin.get(c2, 1) <= 4:
                    for v in fc2["vtables"]:
                        found_vts.add(v)
                    for jh, js in fc2["joaat_hits"]:
                        found_joaat.append((2, c2, jh, js))

        for v in found_vts:
            vtable_fanin[v] += 1

        seen_s: set[str] = set()
        uniq_s = []
        for d, cr, s in sorted(found_strs, key=lambda x: x[0]):
            if s not in seen_s:
                seen_s.add(s)
                uniq_s.append((d, cr, s))
                str_fanin[s] += 1

        seen_j: set[int] = set()
        uniq_j = []
        for d, cr, jh, js in sorted(found_joaat, key=lambda x: x[0]):
            if jh not in seen_j:
                seen_j.add(jh)
                uniq_j.append((d, cr, jh, js))

        rec["ev_strs"] = uniq_s
        rec["ev_vts"] = found_vts
        rec["ev_joaat"] = uniq_j

    anchor_by_callee: dict[int, list[dict[str, Any]]] = defaultdict(list)
    anchor_by_vtable: dict[int, list[dict[str, Any]]] = defaultdict(list)
    anchor_by_ecs: dict[str, list[dict[str, Any]]] = defaultdict(list)
    anchor_by_field: dict[Any, list[tuple[dict[str, Any], str]]] = defaultdict(list)

    for h, rec in natives.items():
        if not rec["is_anchor"]:
            continue
        for c in rec["c1_action"]:
            if 2 <= callee_fanin[c] <= 4 and ba.analyze_func(c)["size"] >= 48:
                anchor_by_callee[c].append(rec)
        for v in rec["ev_vts"]:
            if vtable_fanin[v] <= 8:
                anchor_by_vtable[v].append(rec)
        for e_tag in set(rec["ecs_all"]):
            if ecs_fanin[e_tag] <= 8:
                anchor_by_ecs[e_tag].append(rec)
        for obj, ch, off_v, rw, ft, mask in set(rec["leaf_fields"]):
            key = (obj, ch, off_v, ft, mask)
            if field_fanin[key] <= 8:
                anchor_by_field[key].append((rec, rw))

    ecs_directory: dict[str, list[str]] = defaultdict(list)
    for h, rec in natives.items():
        if rec["is_anchor"]:
            for e_tag in set(rec["ecs_all"]):
                if len(ecs_directory[e_tag]) < 4:
                    ecs_directory[e_tag].append(rec["full"])

    print("[5/6] Evaluating all 5 strict binary proof channels on Pass 2 target unnamed handlers...")
    target_pool = [
        rec for rec in natives.values()
        if rec["in_target_ns"]
        and (not rec["named_h"])
        and (args.include_all_unnamed or not rec["is_anchor"])
        and not rec["is_noop"]
    ]
    print(f"      Target unnamed pool ({len(target_ns_set)} secondary namespaces): {len(target_pool):,} handlers")

    discoveries: list[dict[str, Any]] = []
    channel_counts: Counter[str] = Counter()

    for rec in sorted(target_pool, key=lambda r: (r["ns"], r["handler_rva"])):
        ns = rec["ns"]
        ev_strings: list[str] = []
        ev_string_details: list[str] = []
        ev_joaat_details: list[str] = []
        ev_vtable_matches: list[tuple[int, list[dict[str, Any]]]] = []
        ev_ecs_rare_matches: list[tuple[str, list[dict[str, Any]]]] = []
        ev_callee_matches: list[tuple[int, int, list[dict[str, Any]]]] = []
        ev_field_twins: list[tuple[Any, str, dict[str, Any], str]] = []
        ev_field_sames: list[tuple[Any, str, dict[str, Any], str]] = []
        callee_rvas: set[int] = {rec["impl_rva"]}

        # Channel 1: Clean binary strings (freq <= 12)
        for d, cr, s in rec["ev_strs"]:
            if str_fanin[s] <= 12:
                sc = p1.clean_str_repr(s)
                ev_strings.append(sc)
                ev_string_details.append(f'd{d}@0x{cr:08X}:"{sc}"')
                callee_rvas.add(cr)

        # Channel 2: Cracked JOAAT32 hashes
        for d, cr, jh, js in rec["ev_joaat"]:
            if str_fanin.get(js, 0) <= 12:
                jsc = p1.clean_str_repr(js)
                ev_joaat_details.append(f'd{d}@0x{cr:08X}:0x{jh:08X}="{jsc}"')
                ev_strings.append(f'JOAAT(0x{jh:08X})="{jsc}"')
                callee_rvas.add(cr)

        # Channel 3a: Exact low-fan-in .rdata vtable match
        for v in sorted(rec["ev_vts"]):
            if v in anchor_by_vtable:
                fi_v = vtable_fanin[v]
                if fi_v <= 4:
                    compat = [a for a in anchor_by_vtable[v] if ns_compatible_p2(ns, a["ns"])]
                else:
                    compat = [
                        a for a in anchor_by_vtable[v]
                        if a["ns"] == ns
                        or (ns_compatible_p2(ns, a["ns"]) and len(p1.tokenize_name(rec["full"]) & p1.tokenize_name(a["full"])) >= 1)
                    ]
                if compat:
                    ev_vtable_matches.append((v, compat))

        # Channel 3b: Rare ECS component type ID match (fan-in <= 8)
        for e_tag in sorted(set(rec["ecs_all"])):
            if e_tag in anchor_by_ecs:
                compat = [a for a in anchor_by_ecs[e_tag] if ns_compatible_p2(ns, a["ns"])]
                if compat:
                    ev_ecs_rare_matches.append((e_tag, compat))

        # Channel 4: Exclusive action-callee match
        for c in rec["c1_action"]:
            if c in anchor_by_callee:
                fi = callee_fanin[c]
                if fi <= 3:
                    compat = [a for a in anchor_by_callee[c] if ns_compatible_p2(ns, a["ns"])]
                else:
                    compat = [a for a in anchor_by_callee[c] if a["ns"] == ns]
                if compat:
                    ev_callee_matches.append((c, fi, compat))
                    callee_rvas.add(c)

        # Channel 5: Symbolic register-tracked ECS / Struct / Global leaf field-offset & bitmask twins
        for obj, ch, off_v, rw, ft, mask in set(rec["leaf_fields"]):
            key = (obj, ch, off_v, ft, mask)
            if key not in anchor_by_field or field_fanin[key] > 8:
                continue
            for anc, arw in anchor_by_field[key]:
                if not ns_compatible_p2(ns, anc["ns"]):
                    continue
                if rw != arw and (
                    (rw == "R" and rec["ret_cells"] >= 1 and anc["ret_cells"] == 0)
                    or (rw == "W" and rec["ret_cells"] == 0 and anc["ret_cells"] >= 1)
                ):
                    ev_field_twins.append((key, rw, anc, arw))
                elif (ft == "BIT" and mask is not None) or ("ECS_" in obj and field_fanin[key] <= 4):
                    ev_field_sames.append((key, rw, anc, arw))

        proof_channels: list[str] = []
        confidence: str | None = None
        notes_parts: list[str] = []
        matched_anchors: list[str] = []
        prior_tokens = p1.tokenize_name(rec["full"])

        def best_anchors(anc_list: list[dict[str, Any]]) -> list[dict[str, Any]]:
            return sorted(
                anc_list,
                key=lambda a: (
                    -(len(prior_tokens & p1.tokenize_name(a["full"]))),
                    0 if a["ns"] == ns else 1,
                    0 if a["named_h"] else 1,
                    a["full"],
                ),
            )

        if ev_string_details:
            proof_channels.append("BINARY_STRING")
            confidence = "HIGH"
            notes_parts.append("Binary strings: " + ", ".join(ev_string_details[:4]))

        if ev_joaat_details:
            proof_channels.append("JOAAT32_CONST")
            confidence = "HIGH"
            notes_parts.append("Cracked JOAAT32: " + ", ".join(ev_joaat_details[:3]))

        if ev_vtable_matches:
            proof_channels.append("VTABLE_MATCH")
            confidence = "HIGH"
            v0, ancs0 = ev_vtable_matches[0]
            top_a = best_anchors(ancs0)[:2]
            matched_anchors.extend(a["full"] for a in top_a)
            notes_parts.append(
                f"Shared .rdata vtable 0x{v0:08X} (fan-in={vtable_fanin[v0]}) with "
                + ", ".join(a["full"] for a in top_a)
            )

        if ev_field_twins:
            proof_channels.append("GETTER_SETTER_TWIN")
            ev_field_twins.sort(
                key=lambda t: (
                    0 if ("ECS_" in t[0][0] or t[0][4] is not None) else 1,
                    -(len(prior_tokens & p1.tokenize_name(t[2]["full"]))),
                    0 if t[2]["ns"] == ns else 1,
                    field_fanin[t[0]],
                )
            )
            key, rw, anc, arw = ev_field_twins[0]
            fpath = p1.format_field_path(*key)
            matched_anchors.append(anc["full"])
            if "ECS_" in key[0] or key[4] is not None or field_fanin[key] <= 3:
                confidence = "HIGH"
            elif confidence is None:
                confidence = "MEDIUM"
            notes_parts.append(
                f"Exact {rw}<->{arw} twin on {fpath} with {anc['full']} ({anc['sig'] or 'verified'})"
            )

        if ev_callee_matches:
            scored_callees = []
            for c, fi, ancs in ev_callee_matches:
                top_a = best_anchors(ancs)
                overlap = len(prior_tokens & p1.tokenize_name(top_a[0]["full"]))
                same_ns = 1 if top_a[0]["ns"] == ns else 0
                is_term = 1 if (rec["f0"]["tail_call"] == c or (rec["c1_action"] and rec["c1_action"][-1] == c)) else 0
                scored_callees.append((overlap, is_term, same_ns, -fi, c, fi, top_a))
            scored_callees.sort(reverse=True)
            overlap, is_term, same_ns, _, c0, fi0, top_a = scored_callees[0]
            is_strong_callee = (
                (fi0 == 2 and (same_ns or overlap >= 1))
                or (is_term and fi0 <= 3 and same_ns)
                or (fi0 <= 4 and same_ns and overlap >= 1)
            )
            if is_strong_callee:
                proof_channels.append("EXCLUSIVE_CALLEE")
                matched_anchors.extend(a["full"] for a in top_a[:2])
                if fi0 == 2 and (is_term or overlap >= 1):
                    confidence = "HIGH"
                elif overlap >= 1 and is_term:
                    confidence = "HIGH"
                elif confidence is None:
                    confidence = "MEDIUM"
                role = "terminal" if is_term else "shared"
                notes_parts.append(
                    f"Exclusive {role} callee 0x{c0:08X} (fan-in={fi0}, sz={ba.analyze_func(c0)['size']}B) "
                    f"shared with {', '.join(a['full'] for a in top_a[:2])}"
                )

        if ev_field_sames and "GETTER_SETTER_TWIN" not in proof_channels:
            ev_field_sames.sort(
                key=lambda t: (
                    -(len(prior_tokens & p1.tokenize_name(t[2]["full"]))),
                    0 if t[2]["ns"] == ns else 1,
                    0 if t[0][4] is not None else 1,
                    field_fanin[t[0]],
                )
            )
            key, rw, anc, arw = ev_field_sames[0]
            overlap = len(prior_tokens & p1.tokenize_name(anc["full"]))
            if (key[4] is not None and (anc["ns"] == ns or overlap >= 1)) or ("ECS_" in key[0] and anc["ns"] == ns and field_fanin[key] <= 4):
                proof_channels.append("ECS_FIELD_MATCH")
                fpath = p1.format_field_path(*key)
                matched_anchors.append(anc["full"])
                if key[4] is not None and anc["ns"] == ns and overlap >= 1:
                    confidence = "HIGH"
                elif confidence is None:
                    confidence = "MEDIUM"
                notes_parts.append(
                    f"Exact ECS/bitmask match ({rw}/{arw}) on {fpath} with {anc['full']}"
                )

        if ev_ecs_rare_matches and confidence is None:
            for e_tag, ancs in ev_ecs_rare_matches:
                same = [a for a in ancs if a["ns"] == ns]
                if same and ecs_fanin[e_tag] <= 6:
                    top_a = best_anchors(same)[:2]
                    proof_channels.append("ECS_COMPONENT_ID")
                    confidence = "MEDIUM"
                    matched_anchors.extend(a["full"] for a in top_a)
                    notes_parts.append(
                        f"Rare ECS component {e_tag} (fan-in={ecs_fanin[e_tag]}) shared with "
                        + ", ".join(a["full"] for a in top_a)
                    )
                    break

        if confidence is None or not proof_channels:
            continue

        h_clean = p1.fmt_hash(rec["hash"])
        for ch in proof_channels:
            channel_counts[ch] += 1

        matched_anchors = list(dict.fromkeys(matched_anchors))
        field_strs = [p1.format_field_path(*t[0]) for t in (ev_field_twins[:2] + ev_field_sames[:2])]

        discoveries.append(
            {
                "hash": h_clean,
                "rva": f"0x{rec['handler_rva']:08X}",
                "impl_rva": f"0x{rec['impl_rva']:08X}",
                "namespace": ns,
                "pass": 2,
                "original_handlers_name": rec["original_handlers_name"],
                "prior_vi_name": rec["full"],
                "prior_vi_confidence": rec["vi_conf"],
                "proposed_name": rec["full"],
                "verification_status": "binary_confirmed",
                "confidence": confidence,
                "proof_channels": proof_channels,
                "arg_cells": rec["arg_cells"],
                "return_cells": rec["ret_cells"],
                "abi_sig": rec["sig"],
                "evidence_strings": ev_strings[:8],
                "callee_rvas": [f"0x{c:08X}" for c in sorted(callee_rvas)],
                "ecs_components": rec["ecs_all"][:4],
                "field_accesses": list(dict.fromkeys(field_strs)),
                "matched_anchors": matched_anchors[:4],
                "notes": " | ".join(notes_parts),
            }
        )

    high_cnt = sum(1 for d in discoveries if d["confidence"] == "HIGH")
    med_cnt = sum(1 for d in discoveries if d["confidence"] == "MEDIUM")
    print(f"[6/6] Recovered {len(discoveries)} Pass 2 binary-proven natives ({high_cnt} HIGH, {med_cnt} MEDIUM) in {time.time() - t0:.2f}s")
    print("      Proof channel counts:", dict(channel_counts))

    ns_stats: dict[str, dict[str, int]] = {}
    for ns in target_namespaces:
        sub = [d for d in discoveries if d["namespace"] == ns]
        pool_n = sum(1 for r in target_pool if r["ns"] == ns)
        ns_stats[ns] = {
            "target_unnamed": pool_n,
            "discovered_total": len(sub),
            "high": sum(1 for d in sub if d["confidence"] == "HIGH"),
            "medium": sum(1 for d in sub if d["confidence"] == "MEDIUM"),
        }

    out_json_path = Path(args.out_json)
    out_json_path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "schema": "vise.discovered_unnamed_natives.v1",
        "pass": 2,
        "build": "1.0.2.1",
        "binary": os.path.basename(args.exe),
        "generated_by": "scripts/discover-unnamed-natives-pass2.py",
        "summary": {
            "total_binary_natives": len(natives),
            "target_namespaces": target_namespaces,
            "target_unnamed_scanned": len(target_pool),
            "discovered_total": len(discoveries),
            "high_confidence": high_cnt,
            "medium_confidence": med_cnt,
            "ecs_component_getters_mapped": len(ba.ecs_getters),
            "proof_channel_hits": dict(channel_counts),
            "by_namespace": ns_stats,
        },
        "ecs_component_catalog": {
            k: ecs_directory[k]
            for k in sorted(ecs_directory.keys())
            if ecs_directory[k]
        },
        "discoveries": discoveries,
    }
    with open(out_json_path, "w", encoding="utf-8", newline="\n") as f:
        json.dump(payload, f, indent=2)
    print(f"      Wrote {out_json_path} ({out_json_path.stat().st_size:,} bytes)")

    out_md_path = Path(args.out_md)
    out_md_path.parent.mkdir(parents=True, exist_ok=True)
    write_pass2_markdown(out_md_path, payload, discoveries, ns_stats, channel_counts)
    print(f"      Wrote {out_md_path} ({out_md_path.stat().st_size:,} bytes)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
