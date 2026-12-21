#!/usr/bin/env python3
"""
Extract and cross-reference all GTA VI Xbox Series 1.0.2.1 (Scarlett) ECS
component getters from game_scarlett_master.exe (READ-ONLY).

Extracts:
  1. Fixed-domain ECS component getters across:
       - CVehicleECS (domain 2, tag 0x40000, descriptor 0x0ABBDFE4/0x0ABBDFF0/0x0ABBE000)
       - CPedECS     (domain 3, tag 0x60000, descriptor 0x0ABBEECC/0x0ABBEED8/0x0ABBEEE8)
       - CObjectECS  (domain 4, tag 0x80000, descriptor 0x0ABBE024/0x0ABBE030/0x0ABBE040)
     separating pure pointer getters (`void* GetComponent(uint32_t entity_id)`)
     from pool-index getters (`bool TryGetPoolIndex(uint32_t entity_id, uint32_t* out)`).
  2. Polymorphic cross-domain ECS getters (`bextr eax, ecx, 0x511`) indexing
     `g_EcsDomainRegistry` at RVA `0x0ABBF3B0` (stride `0x238`, global-to-local
     byte table at `+0x38..+0x237`), plus statically proven global->local mappings
     from component teardown routines.
  3. Cross-references every catalogued 1.0.2.1 script native (`profiles/natives.1.0.2.1.json`
     enriched with binary-proven names from `docs/re-deep/discovered-unnamed-natives.json`)
     and performs symbolic register tracking to record observed struct field offsets,
     types, read/write modes, and bitmasks.

Output:
  - docs/re-deep/ecs-components-1.0.2.1.json
"""

from __future__ import annotations

import argparse
import json
import os
import re
import struct
import sys
import time
from collections import Counter, defaultdict
from pathlib import Path
from typing import Any

import capstone
import pefile

DEFAULT_EXE = r"F:\gta6\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe"
DEFAULT_PROFILES = "profiles/natives.1.0.2.1.json"
DEFAULT_DISCOVERED = "docs/re-deep/discovered-unnamed-natives.json"
DEFAULT_OUT_JSON = "docs/re-deep/ecs-components-1.0.2.1.json"

ECS_DOMAINS: dict[int, dict[str, Any]] = {
    0x40000: {
        "name": "CVehicleECS",
        "domain_id": 2,
        "entity_type_byte": 2,
        "resolver_rva": "0x00D35050",
        "rtti_hash": "0xF820AAA9",
        "components_per_entity_rva": "0x0ABBDFE4",
        "index_table_rva": "0x0ABBDFF0",
        "pools_rva": "0x0ABBE000",
    },
    0x60000: {
        "name": "CPedECS",
        "domain_id": 3,
        "entity_type_byte": 3,
        "resolver_rva": "0x0526E340",
        "rtti_hash": "0x94821659",
        "components_per_entity_rva": "0x0ABBEECC",
        "index_table_rva": "0x0ABBEED8",
        "pools_rva": "0x0ABBEEE8",
    },
    0x80000: {
        "name": "CObjectECS",
        "domain_id": 4,
        "entity_type_byte": 4,
        "resolver_rva": "0x0133BBD0",
        "rtti_hash": "0x9CEC50B6",
        "components_per_entity_rva": "0x0ABBE024",
        "index_table_rva": "0x0ABBE030",
        "pools_rva": "0x0ABBE040",
    },
}

# Descriptor RVA -> domain tag (for mapping teardown routines)
DESC_TABLE_TO_DOMAIN: dict[int, int] = {
    0x0ABBDFF0: 0x40000,
    0x0ABBEED8: 0x60000,
    0x0ABBE030: 0x80000,
}

ECS_DOMAIN_REGISTRY_RVA = 0x0ABBF3B0
ECS_DOMAIN_DESC_STRIDE = 0x238
ECS_GLOBAL_MAP_OFFSET = 0x38

# 100% binary-verified component identities (verified via disassembly / runtime calls)
KNOWN_FIXED_COMPONENTS: dict[str, dict[str, str]] = {
    "CVehicleECS_C12": {
        "known_name": "CVehiclePowertrainComponent",
        "notes": "Verified via VEHICLE::_HAS_NITROUS / IS_NITROUS_ACTIVE / _SET_NITROUS_LEVEL / _OVERRIDE_NITROUS_CAPACITY (+0xA4 level, +0xA8 capacity, +0xAC active).",
    },
    "CVehicleECS_C1E": {
        "known_name": "CVehicleModComponent",
        "notes": "Verified via VEHICLE::SET_VEHICLE_MOD_KIT / _ADD_MOD_ITEM_TO_VEHICLE / _GET_MOD_KIT_ITEMS (0x04E68150, +0x2E0 fitted mod kit hash).",
    },
    "CPedECS_C26": {
        "known_name": "CPedInventoryComponent",
        "notes": "Verified via 0x02EDE700 -> 0x004DD470 -> 0x004DD490 (+0x18 CInventory*, +0x190 weapon transaction queue).",
    },
    "CPedECS_C33": {
        "known_name": "CPedPlayerControlComponent",
        "notes": "Primary player interaction/targeting/focus/input component (+0x1008/+0x1080/+0x10C8/+0x10E0/+0x10E8).",
    },
}

KNOWN_POLYMORPHIC_COMPONENTS: dict[str, dict[str, str]] = {
    "GlobalECS_G1D": {
        "known_name": "CVisibilityComponent",
        "notes": "Verified via 0x04FF0CE0 (map_off 0x55): entity visibility state flags at +0x28 (bit 0x02 neighbor flag).",
    },
    "GlobalECS_G3F": {
        "known_name": "CVehicleLockComponent",
        "notes": "Verified via 0x000F7490 (map_off 0x77): vehicle lock / hotwire state record.",
    },
    "GlobalECS_G40": {
        "known_name": "CVehicleModComponent",
        "notes": "Verified via 0x04E681D0 (map_off 0x78): polymorphic accessor for CVehicleModComponent (matches CVehicleECS_C1E).",
    },
}

# Known native stub lock/unlock & generic runtime helpers to ignore as action callees
LOCK_AND_PLUMBING_RVAS: set[int] = {
    0x00004B40,  # global script lock acquire (0x0AAD44E0)
    0x04D9DAB0,  # global script lock release
    0x055DB994,  # TLS / thread check
    0x04F61F30,  # script thread context lookup
    0x04F61E80,  # script resource lookup
    0x04F61F00,  # script thread helper
    0x04D9C130,  # generic memcpy/memset helper
    0x04D9C140,  # generic helper
    0x04EC8B40,  # generic UI/script helper
    0x002A6520,  # EntityToGuid
    0x0004C030,  # CTask::operator new
    0x01A5F680,  # GivePedTask
}

CORE_RESOLVERS: dict[int, str] = {
    0x00D35050: "CVehicle",
    0x0526E340: "CPed",
    0x007BA630: "CEntity",
    0x00350170: "CPhysical",
    0x00A54D90: "CBaseModelInfo",
    0x004B0330: "CPlayerInfo",
    0x0133BBD0: "CObject",
    0x04EE7630: "CCamManager",
}

REG64_MAP: dict[str, str] = {
    "rax": "rax", "eax": "rax", "ax": "rax", "al": "rax",
    "rbx": "rbx", "ebx": "rbx", "bx": "rbx", "bl": "rbx",
    "rcx": "rcx", "ecx": "rcx", "cx": "rcx", "cl": "rcx",
    "rdx": "rdx", "edx": "rdx", "dx": "rdx", "dl": "rdx",
    "rsi": "rsi", "esi": "rsi", "si": "rsi", "sil": "rsi",
    "rdi": "rdi", "edi": "rdi", "di": "rdi", "dil": "rdi",
    "r8": "r8", "r8d": "r8", "r8w": "r8", "r8b": "r8",
    "r9": "r9", "r9d": "r9", "r9w": "r9", "r9b": "r9",
    "r10": "r10", "r10d": "r10", "r10w": "r10", "r10b": "r10",
    "r11": "r11", "r11d": "r11", "r11w": "r11", "r11b": "r11",
    "r12": "r12", "r12d": "r12", "r12w": "r12", "r12b": "r12",
    "r13": "r13", "r13d": "r13", "r13w": "r13", "r13b": "r13",
    "r14": "r14", "r14d": "r14", "r14w": "r14", "r14b": "r14",
    "r15": "r15", "r15d": "r15", "r15w": "r15", "r15b": "r15",
}


def normalize_bitmask(val: int | None) -> int | None:
    if val is None or val <= 0 or val >= 0xFFFFFFFF:
        return None
    if val in (0xFF, 0xFFFF, 0xFFFFFF):
        return None
    if bin(val).count("1") > 4:
        return None
    return val


class ScarlettEcsAnalyzer:
    def __init__(self, exe_path: str) -> None:
        self.exe_path = exe_path
        pe = pefile.PE(exe_path, fast_load=True)
        self.image_base: int = pe.OPTIONAL_HEADER.ImageBase
        self.size_of_image: int = pe.OPTIONAL_HEADER.SizeOfImage
        self.timestamp: int = pe.FILE_HEADER.TimeDateStamp

        self.sections: dict[str, tuple[int, int, bytes]] = {}
        with open(exe_path, "rb") as fp:
            for s in pe.sections:
                nm = s.Name.decode("ascii", errors="ignore").rstrip("\x00")
                fp.seek(s.PointerToRawData)
                raw = fp.read(s.SizeOfRawData)
                if nm not in self.sections:
                    self.sections[nm] = (s.VirtualAddress, s.Misc_VirtualSize, raw)

        self.text_va, self.text_vs, self.text_b = self.sections[".text"]
        self.rdata_va, self.rdata_vs, self.rdata_b = self.sections[".rdata"]
        self.data_va, self.data_vs, self.data_b = self.sections[".data"]
        _, _, pdata_b = self.sections[".pdata"]

        self.pdata: dict[int, int] = {}
        for i in range(len(pdata_b) // 12):
            b_rva, e_rva, _ = struct.unpack_from("<III", pdata_b, i * 12)
            if b_rva == 0 and e_rva == 0:
                break
            self.pdata[b_rva] = e_rva

        self.md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        self.dis_cache: dict[int, tuple[list[Any], int, int]] = {}
        self.call_cache: dict[int, list[int]] = {}

        # Discovered ECS getters
        # rva -> {kind, domain_tag, domain_name, comp_id, tag, backing_pool_rva?}
        self.fixed_getters: dict[int, dict[str, Any]] = {}
        # rva -> {kind, global_id, map_off, tag}
        self.poly_getters: dict[int, dict[str, Any]] = {}
        # global_id -> set[(domain_name, local_comp_id)]
        self.global_to_local_evidence: dict[int, set[tuple[str, int]]] = defaultdict(set)

        self._discover_fixed_ecs_getters()
        self._discover_polymorphic_ecs_getters()
        self._discover_global_local_mappings()

        # Combined map of pointer-returning ECS getters (rva -> tag)
        self.pointer_getters: dict[int, str] = {}
        for rva, info in self.fixed_getters.items():
            if info["kind"] == "pointer_getter":
                self.pointer_getters[rva] = info["tag"]
        for rva, info in self.poly_getters.items():
            if info["kind"] == "pointer_getter":
                self.pointer_getters[rva] = info["tag"]

        # Combined map of ALL ECS accessor entrypoints (rva -> tag)
        self.all_ecs_rvas: dict[int, str] = {}
        for rva, info in self.fixed_getters.items():
            self.all_ecs_rvas[rva] = info["tag"]
        for rva, info in self.poly_getters.items():
            self.all_ecs_rvas[rva] = info["tag"]

    def rip_target(self, insn: Any) -> int | None:
        op = insn.op_str
        if "[rip +" in op:
            try:
                disp = int(op.split("[rip + ")[1].split("]")[0], 16)
                return (insn.address + insn.size + disp) - self.image_base
            except ValueError:
                return None
        if "[rip -" in op:
            try:
                disp = int(op.split("[rip - ")[1].split("]")[0], 16)
                return (insn.address + insn.size - disp) - self.image_base
            except ValueError:
                return None
        return None

    def _discover_fixed_ecs_getters(self) -> None:
        """
        Scan .text for all standalone fixed-domain ECS component getters:
          - Pure pointer getters: `void* GetComponent(uint32_t entity_id)`
          - Pool-index getters:   `bool TryGetPoolIndex(uint32_t entity_id, uint32_t* out_idx)`
        """
        pos = 0
        pat = b"\x00\x00\x3e\x00"
        seen_starts: set[int] = set()
        while True:
            idx = self.text_b.find(pat, pos)
            if idx == -1:
                break
            pos = idx + 1
            start = idx & ~0xF
            if start in seen_starts:
                continue
            seen_starts.add(start)

            rva = self.text_va + start
            insns: list[Any] = []
            for ins in self.md.disasm(self.text_b[start : start + 144], self.image_base + rva):
                if ins.mnemonic == "int3":
                    break
                insns.append(ins)
            if len(insns) < 10:
                continue

            # Must validate domain mask 0x3e0000 and slot mask 0x1ffff and sentinel 0xffff
            has_3e = any("0x3e0000" in i.op_str for i in insns[:5])
            has_1ffff = any("0x1ffff" in i.op_str for i in insns[:12])
            has_ffff = any("0xffff" in i.op_str for i in insns[:16])
            if not (has_3e and has_1ffff and has_ffff):
                continue

            # Reject mid-function false positives that don't take entity_id in rcx/ecx
            if insns[0].mnemonic == "mov" and not (
                insns[0].op_str.endswith(", ecx") or insns[0].op_str.endswith(", rcx")
            ):
                continue

            pool_tag: int | None = None
            comp_id: int | None = None
            stride_rva: int | None = None
            table_rva: int | None = None
            pools_rva: int | None = None
            backing_pool_rva: int | None = None
            has_div = False
            has_vcall = False
            has_ret = False

            for ins in insns[:32]:
                m, op = ins.mnemonic, ins.op_str
                rt = self.rip_target(ins)
                if m == "ret":
                    has_ret = True
                    break
                if m == "div":
                    has_div = True
                if m == "call" and "[" in op:
                    has_vcall = True
                if m == "cmp" and ", 0x" in op and "0xffff" not in op and pool_tag is None:
                    try:
                        pool_tag = int(op.split(", 0x")[1], 16)
                    except ValueError:
                        pass
                elif m == "imul" and "[rip" in op and stride_rva is None:
                    stride_rva = rt
                elif m == "mov" and "[rip" in op and "qword" in op:
                    if table_rva is None:
                        table_rva = rt
                    elif pools_rva is None:
                        pools_rva = rt
                    elif backing_pool_rva is None:
                        backing_pool_rva = rt
                elif m == "add" and ", " in op and op.startswith(("ecx,", "edx,", "eax,", "r8d,", "r9d,")):
                    try:
                        comp_id = int(op.split(", ")[1], 0)
                    except ValueError:
                        pass
                elif m == "inc" and op in ("ecx", "edx", "eax", "r8d", "r9d") and comp_id is None:
                    comp_id = 1
                elif m == "imul" and "+ 0x" in op and comp_id is None:
                    try:
                        off = int(op.split("+ 0x")[1].split("]")[0], 16)
                        if (off & 0xF) == 8:
                            comp_id = off >> 4
                    except ValueError:
                        pass
                elif m == "imul" and "+ 8]" in op and comp_id is None:
                    comp_id = 0

            if not has_ret or pool_tag not in ECS_DOMAINS or comp_id is None:
                continue

            domain_name = ECS_DOMAINS[pool_tag]["name"]
            tag = f"{domain_name}_C{comp_id:02X}"
            if has_div:
                kind = "pool_index_getter"
            elif has_vcall:
                kind = "visitor_dispatcher"
            else:
                kind = "pointer_getter"
            self.fixed_getters[rva] = {
                "kind": kind,
                "domain_tag": pool_tag,
                "domain_name": domain_name,
                "comp_id": comp_id,
                "tag": tag,
                "stride_rva": stride_rva,
                "table_rva": table_rva,
                "pools_rva": pools_rva,
                "backing_pool_rva": backing_pool_rva,
            }

    def _discover_polymorphic_ecs_getters(self) -> None:
        """
        Scan .text for all cross-domain polymorphic ECS getters using `bextr ..., 0x511`
        indexing `g_EcsDomainRegistry` (0x0ABBF3B0, stride 0x238, global->local map at +0x38).
        """
        pos = 0
        pat = b"\x11\x05\x00\x00"
        seen_starts: set[int] = set()
        while True:
            idx = self.text_b.find(pat, pos)
            if idx == -1:
                break
            pos = idx + 1
            start = (idx - 1) & ~0xF
            if start in seen_starts:
                continue
            seen_starts.add(start)

            rva = self.text_va + start
            insns: list[Any] = []
            for ins in self.md.disasm(self.text_b[start : start + 160], self.image_base + rva):
                if ins.mnemonic == "int3":
                    break
                insns.append(ins)
            if len(insns) < 12:
                continue

            has_bextr = any(i.mnemonic == "bextr" for i in insns[:6])
            has_238 = any("0x238" in i.op_str for i in insns[:8])
            has_ffff = any("0xffff" in i.op_str for i in insns[:22])
            if not (has_bextr and has_238 and has_ffff):
                continue

            tbl_rva: int | None = None
            map_off: int | None = None
            is_dispatch = any(i.mnemonic == "jmp" and i.op_str == "rax" for i in insns)
            for ins in insns[:16]:
                if ins.mnemonic == "lea" and "[rip" in ins.op_str and tbl_rva is None:
                    tbl_rva = self.rip_target(ins)
                elif ins.mnemonic == "movzx" and "byte ptr [" in ins.op_str and "+ 0x" in ins.op_str and map_off is None:
                    try:
                        map_off = int(ins.op_str.split("+ 0x")[1].split("]")[0], 16)
                    except ValueError:
                        pass

            if tbl_rva != ECS_DOMAIN_REGISTRY_RVA or map_off is None or map_off < ECS_GLOBAL_MAP_OFFSET:
                continue

            global_id = map_off - ECS_GLOBAL_MAP_OFFSET
            tag = f"GlobalECS_G{global_id:02X}"
            kind = "event_dispatcher" if is_dispatch else "pointer_getter"
            self.poly_getters[rva] = {
                "kind": kind,
                "global_id": global_id,
                "map_off": map_off,
                "tag": tag,
            }

    def _discover_global_local_mappings(self) -> None:
        """
        Scan component detach/teardown functions that clear 0xFFFF in BOTH a static
        domain index table (0x0ABBDFF0 / 0x0ABBEED8 / 0x0ABBE030) and the polymorphic
        g_EcsDomainRegistry (0x0ABBF3B0) within the same basic block.
        """
        # Locate LEA r64, [rip + disp32] targeting 0x0ABBF3B0 outside polymorphic getters
        for m in re.finditer(rb"[\x48\x4c]\x8d[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]", self.text_b):
            o = m.start()
            if o + 7 > len(self.text_b):
                continue
            disp = struct.unpack_from("<i", self.text_b, o + 3)[0]
            tgt = self.text_va + o + 7 + disp
            if tgt != ECS_DOMAIN_REGISTRY_RVA:
                continue
            rva = self.text_va + o
            if (rva & ~0xF) in self.poly_getters:
                continue

            # Disassemble a small window around this teardown site
            win_start = max(0, o - 64)
            win_end = min(len(self.text_b), o + 96)
            insns = list(self.md.disasm(self.text_b[win_start:win_end], self.image_base + self.text_va + win_start))
            static_dom: int | None = None
            local_cids: list[int] = []
            global_offs: list[int] = []
            saw_clear_ffff = False

            for ins in insns:
                rt = self.rip_target(ins)
                if rt in DESC_TABLE_TO_DOMAIN:
                    static_dom = DESC_TABLE_TO_DOMAIN[rt]
                elif ins.mnemonic == "add" and ", " in ins.op_str and ins.op_str.startswith(("ecx,", "eax,", "edx,")):
                    try:
                        v = int(ins.op_str.split(", ")[1], 0)
                        if 0 <= v <= 0x60:
                            local_cids.append(v)
                    except ValueError:
                        pass
                elif ins.mnemonic == "inc" and ins.op_str in ("ecx", "eax", "edx"):
                    local_cids.append(1)
                elif ins.mnemonic == "mov" and "word ptr [" in ins.op_str and ins.op_str.endswith(", 0xffff"):
                    saw_clear_ffff = True
                elif ins.mnemonic == "movzx" and "byte ptr [" in ins.op_str and "+ 0x" in ins.op_str:
                    try:
                        mo = int(ins.op_str.split("+ 0x")[1].split("]")[0], 16)
                        if ECS_GLOBAL_MAP_OFFSET <= mo < ECS_DOMAIN_DESC_STRIDE:
                            global_offs.append(mo)
                    except ValueError:
                        pass

            # Only record unambiguous 1:1 mappings (exact 1 local_cid and 1 global_off in teardown)
            if saw_clear_ffff and static_dom is not None and len(local_cids) == 1 and len(global_offs) == 1:
                gid = global_offs[0] - ECS_GLOBAL_MAP_OFFSET
                self.global_to_local_evidence[gid].add((ECS_DOMAINS[static_dom]["name"], local_cids[0]))

    def disasm_func(self, func_rva: int, max_bytes: int = 4096) -> tuple[list[Any], int, int]:
        if func_rva in self.dis_cache:
            return self.dis_cache[func_rva]
        if func_rva in self.pdata:
            end_rva = self.pdata[func_rva]
            size = min(end_rva - func_rva, max_bytes)
            off = func_rva - self.text_va
            if off < 0 or size <= 0 or off + size > len(self.text_b):
                res = ([], 0, func_rva)
                self.dis_cache[func_rva] = res
                return res
            insns = list(self.md.disasm(self.text_b[off : off + size], self.image_base + func_rva))
            res = (insns, end_rva - func_rva, end_rva)
            self.dis_cache[func_rva] = res
            return res

        off = func_rva - self.text_va
        if off < 0 or off >= len(self.text_b):
            res = ([], 0, func_rva)
            self.dis_cache[func_rva] = res
            return res
        chunk = self.text_b[off : min(len(self.text_b), off + 512)]
        insns: list[Any] = []
        max_local_tgt = self.image_base + func_rva
        for insn in self.md.disasm(chunk, self.image_base + func_rva):
            if insn.mnemonic == "int3":
                break
            insns.append(insn)
            m, op = insn.mnemonic, insn.op_str
            if m.startswith("j") and op.startswith("0x"):
                try:
                    t = int(op, 16)
                    if self.image_base + func_rva < t < self.image_base + func_rva + 512:
                        if t > max_local_tgt:
                            max_local_tgt = t
                except ValueError:
                    pass
            if m == "ret" and insn.address + insn.size >= max_local_tgt:
                break
            if m == "jmp":
                is_local = False
                if op.startswith("0x"):
                    try:
                        t = int(op, 16)
                        if self.image_base + func_rva <= t < self.image_base + func_rva + 512:
                            is_local = True
                    except ValueError:
                        pass
                if not is_local and insn.address + insn.size >= max_local_tgt:
                    break
        end_rva = (insns[-1].address + insns[-1].size - self.image_base) if insns else func_rva
        res = (insns, end_rva - func_rva, end_rva)
        self.dis_cache[func_rva] = res
        return res

    def unwrap_thunk(self, func_rva: int, max_hops: int = 3) -> int:
        cur = func_rva
        for _ in range(max_hops):
            insns, _, _ = self.disasm_func(cur)
            if len(insns) == 1 and insns[0].mnemonic == "jmp" and insns[0].op_str.startswith("0x"):
                try:
                    tgt = int(insns[0].op_str, 16) - self.image_base
                    if self.text_va <= tgt < self.text_va + len(self.text_b) and tgt != cur:
                        cur = tgt
                        continue
                except ValueError:
                    pass
            break
        return cur

    def get_direct_calls(self, func_rva: int) -> list[int]:
        if func_rva in self.call_cache:
            return self.call_cache[func_rva]
        insns, _, end_rva = self.disasm_func(func_rva)
        calls: list[int] = []
        for ins in insns:
            if ins.mnemonic in ("call", "jmp") and ins.op_str.startswith("0x"):
                try:
                    tgt = int(ins.op_str, 16) - self.image_base
                    if self.text_va <= tgt < self.text_va + len(self.text_b) and not (func_rva <= tgt < end_rva):
                        calls.append(tgt)
                except ValueError:
                    pass
        self.call_cache[func_rva] = calls
        return calls

    def resolve_native_impl(self, handler_rva: int) -> int:
        calls = self.get_direct_calls(handler_rva)
        cands = [c for c in calls if c not in LOCK_AND_PLUMBING_RVAS and c not in CORE_RESOLVERS]
        if cands:
            return self.unwrap_thunk(cands[-1])
        cands2 = [c for c in calls if c not in LOCK_AND_PLUMBING_RVAS]
        return self.unwrap_thunk(cands2[-1]) if cands2 else handler_rva

    def trace_ecs_usage_and_fields(
        self,
        func_rva: int,
        depth: int = 0,
        initial_obj: tuple[str, tuple[int, ...]] | None = None,
        visited: set[int] | None = None,
    ) -> tuple[list[tuple[str, int, int]], list[tuple[str, tuple[int, ...], int, str, str, int | None]]]:
        """
        Trace ECS getter calls (both fixed-domain and polymorphic) and symbolically
        track returned component pointers through register copies, subobject LEAs,
        pointer derefs, and up to depth-2 helper callees (<= 768 bytes).

        Returns:
          - ecs_hits: list of (tag, getter_rva, depth)
          - fields:   list of (tag, ptr_chain, offset, rw, ftype, bitmask)
        """
        if visited is None:
            visited = set()
        if func_rva in visited:
            return [], []
        visited.add(func_rva)

        insns, _, end_rva = self.disasm_func(func_rva)
        reg_obj: dict[str, tuple[str, tuple[int, ...]]] = {}
        if initial_obj is not None:
            reg_obj["rcx"] = initial_obj

        ecs_hits: list[tuple[str, int, int]] = []
        fields: list[tuple[str, tuple[int, ...], int, str, str, int | None]] = []
        call_count = 0

        for idx, insn in enumerate(insns):
            m, op = insn.mnemonic, insn.op_str
            parts = [p.strip() for p in op.split(",")] if op else []

            if m in ("call", "jmp") and op.startswith("0x"):
                try:
                    tgt = int(op, 16) - self.image_base
                    if self.text_va <= tgt < self.text_va + len(self.text_b) and not (func_rva <= tgt < end_rva):
                        call_count += 1
                        tgt_u = self.unwrap_thunk(tgt)
                        if tgt_u in self.all_ecs_rvas:
                            tag = self.all_ecs_rvas[tgt_u]
                            ecs_hits.append((tag, tgt_u, depth))
                            if tgt_u in self.pointer_getters:
                                reg_obj["rax"] = (tag, ())
                            else:
                                reg_obj.pop("rax", None)
                            for vr in ("rcx", "rdx", "r8", "r9", "r10", "r11"):
                                reg_obj.pop(vr, None)
                            continue
                        if tgt_u in CORE_RESOLVERS:
                            for vr in ("rax", "rcx", "rdx", "r8", "r9", "r10", "r11"):
                                reg_obj.pop(vr, None)
                            continue
                        if depth < 2 and call_count <= 10 and tgt_u not in LOCK_AND_PLUMBING_RVAS:
                            _, sub_sz, _ = self.disasm_func(tgt_u)
                            if 2 <= sub_sz <= 768:
                                init = reg_obj.get("rcx")
                                if init is not None or depth == 0:
                                    sub_hits, sub_fields = self.trace_ecs_usage_and_fields(
                                        tgt_u, depth=depth + 1, initial_obj=init, visited=visited
                                    )
                                    ecs_hits.extend(sub_hits)
                                    fields.extend(sub_fields)
                        for vr in ("rax", "rcx", "rdx", "r8", "r9", "r10", "r11"):
                            reg_obj.pop(vr, None)
                except ValueError:
                    pass
                continue

            if m == "mov" and len(parts) == 2 and parts[0] in REG64_MAP and parts[1] in REG64_MAP:
                dst_r, src_r = REG64_MAP[parts[0]], REG64_MAP[parts[1]]
                if src_r in reg_obj:
                    reg_obj[dst_r] = reg_obj[src_r]
                else:
                    reg_obj.pop(dst_r, None)
                continue

            if m == "lea" and len(parts) == 2 and parts[0] in REG64_MAP and "[" in parts[1] and "rip" not in parts[1]:
                dst_r = REG64_MAP[parts[0]]
                mo = re.search(r"\[([a-z0-9]+)\s*\+\s*0x([0-9a-f]+)\]", parts[1])
                if mo and REG64_MAP.get(mo.group(1)) in reg_obj:
                    obj_t, ch = reg_obj[REG64_MAP[mo.group(1)]]
                    if len(ch) < 2:
                        reg_obj[dst_r] = (obj_t, ch + (int(mo.group(2), 16),))
                    else:
                        reg_obj.pop(dst_r, None)
                else:
                    reg_obj.pop(dst_r, None)
                continue

            if "[" in op and "rip" not in op and "rsp" not in op and "rbp" not in op:
                mo = re.search(r"(byte|word|dword|qword|xmmword|ymmword)?\s*ptr\s*\[([a-z0-9]+)(?:\s*\+\s*0x([0-9a-f]+))?\]", op)
                if mo:
                    width = mo.group(1) or ("f32" if "ss" in m else "f64" if "sd" in m else "unk")
                    base_r = REG64_MAP.get(mo.group(2))
                    off_val = int(mo.group(3), 16) if mo.group(3) else 0
                    if base_r and base_r in reg_obj:
                        obj_t, ch = reg_obj[base_r]
                        mem_on_left = "[" in parts[0]
                        if not mem_on_left and m == "mov" and width == "qword" and len(parts) == 2 and parts[0] in REG64_MAP:
                            dst_r = REG64_MAP[parts[0]]
                            if len(ch) < 2:
                                reg_obj[dst_r] = (obj_t, ch + (off_val,))
                            fields.append((obj_t, ch, off_val, "R", "QWORD", None))
                            continue

                        if m in ("test", "bt"):
                            mask = (
                                normalize_bitmask(int(parts[1], 0))
                                if len(parts) >= 2 and re.fullmatch(r"0x[0-9a-f]+|[0-9]+", parts[1])
                                else None
                            )
                            if mask is not None:
                                fields.append((obj_t, ch, off_val, "R", "BIT", mask))
                        elif m in ("or", "and", "bts", "btr", "btc") and mem_on_left:
                            mask = None
                            if len(parts) >= 2 and re.fullmatch(r"0x[0-9a-f]+|[0-9]+", parts[1]):
                                v = int(parts[1], 0)
                                if m == "and":
                                    bits = 8 if width == "byte" else (16 if width == "word" else 32)
                                    inv = (~v) & ((1 << bits) - 1)
                                    if inv and (inv & (inv - 1)) == 0:
                                        mask = inv
                                else:
                                    mask = normalize_bitmask(v)
                            if mask is not None:
                                fields.append((obj_t, ch, off_val, "W", "BIT", mask))
                        elif m in ("vmovss", "movss", "vucomiss", "vcomiss", "vaddss", "vsubss", "vmulss"):
                            fields.append((obj_t, ch, off_val, "W" if mem_on_left else "R", "F32", None))
                        elif m in ("vmovups", "vmovaps", "movups", "movaps", "vmovdqu", "vmovdqa"):
                            fields.append((obj_t, ch, off_val, "W" if mem_on_left else "R", "VEC", None))
                        elif m in ("mov", "movzx", "movsx", "movsxd") and width in ("byte", "word", "dword", "qword"):
                            bit_mask = None
                            if not mem_on_left and idx + 1 < len(insns):
                                n1 = insns[idx + 1]
                                if n1.mnemonic == "shr" and ", " in n1.op_str:
                                    try:
                                        sh = int(n1.op_str.split(", ")[1], 0)
                                        if 0 <= sh < 32:
                                            bit_mask = 1 << sh
                                    except ValueError:
                                        pass
                                elif n1.mnemonic in ("and", "test") and ", " in n1.op_str:
                                    try:
                                        v = int(n1.op_str.split(", ")[1], 0)
                                        if v and (v & (v - 1)) == 0:
                                            bit_mask = v
                                    except ValueError:
                                        pass
                            if bit_mask is not None:
                                fields.append((obj_t, ch, off_val, "R", "BIT", bit_mask))
                            else:
                                fields.append((obj_t, ch, off_val, "W" if mem_on_left else "R", width.upper(), None))
                        elif m == "cmp" and width in ("byte", "word", "dword", "qword"):
                            fields.append((obj_t, ch, off_val, "R", width.upper(), None))
                continue

            if parts and parts[0] in REG64_MAP and m in ("xor", "pop", "add", "sub", "imul"):
                reg_obj.pop(REG64_MAP[parts[0]], None)

        return ecs_hits, fields


def format_field_path(chain: tuple[int, ...], off: int) -> str:
    return "->".join([f"+0x{c:X}" for c in chain] + [f"+0x{off:X}"])


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Dump and cross-reference GTA VI 1.0.2.1 Scarlett ECS component getters"
    )
    parser.add_argument("--exe", default=DEFAULT_EXE, help="Path to game_scarlett_master.exe (read-only)")
    parser.add_argument("--profiles", default=DEFAULT_PROFILES, help="Path to profiles/natives.1.0.2.1.json")
    parser.add_argument("--discovered", default=DEFAULT_DISCOVERED, help="Path to docs/re-deep/discovered-unnamed-natives.json")
    parser.add_argument("--out-json", default=DEFAULT_OUT_JSON, help="Output JSON path")
    args = parser.parse_args()

    t0 = time.time()
    print(f"[1/4] Loading PE binary (read-only): {args.exe}")
    an = ScarlettEcsAnalyzer(args.exe)

    fixed_ptr_cnt = sum(1 for v in an.fixed_getters.values() if v["kind"] == "pointer_getter")
    fixed_vis_cnt = sum(1 for v in an.fixed_getters.values() if v["kind"] == "visitor_dispatcher")
    fixed_idx_cnt = sum(1 for v in an.fixed_getters.values() if v["kind"] == "pool_index_getter")
    poly_ptr_cnt = sum(1 for v in an.poly_getters.values() if v["kind"] == "pointer_getter")
    poly_disp_cnt = sum(1 for v in an.poly_getters.values() if v["kind"] == "event_dispatcher")
    print(
        f"      Fixed-domain accessors: {len(an.fixed_getters):,} "
        f"({fixed_ptr_cnt} pointer getters, {fixed_vis_cnt} visitor dispatchers, {fixed_idx_cnt} pool-index getters)"
    )
    print(
        f"      Polymorphic accessors : {len(an.poly_getters):,} "
        f"({poly_ptr_cnt} pointer getters, {poly_disp_cnt} event dispatchers)"
    )

    print(f"[2/4] Loading native catalog: {args.profiles} + {args.discovered}")
    with open(args.profiles, "r", encoding="utf-8") as f:
        prof_natives = json.load(f)["natives"]

    discovered_by_hash: dict[str, dict[str, Any]] = {}
    if args.discovered and os.path.exists(args.discovered):
        with open(args.discovered, "r", encoding="utf-8") as f:
            disc_data = json.load(f)
        for d in disc_data.get("discoveries", []):
            discovered_by_hash[d["hash"].upper()] = d

    print(f"[3/4] Cross-referencing {len(prof_natives):,} script natives & extracting symbolic field offsets...")
    # tag -> dict[native_hash -> record]
    comp_natives: dict[str, dict[str, dict[str, Any]]] = defaultdict(dict)
    # tag -> dict[(chain, off, ftype, mask) -> {rw_set, natives_set}]
    comp_fields: dict[str, dict[tuple[tuple[int, ...], int, str, int | None], dict[str, set[str]]]] = defaultdict(
        lambda: defaultdict(lambda: {"rw": set(), "natives": set()})
    )

    natives_touching_ecs: set[str] = set()
    for n in prof_natives:
        h = f"0x{int(n['hash'], 16):016X}"
        handler_rva = int(n["rva"], 16)
        disc = discovered_by_hash.get(h)
        name = disc["proposed_name"] if disc else n["name"]
        is_discovered = bool(disc)

        impl_rva = an.resolve_native_impl(handler_rva)
        ecs_hits, fields = an.trace_ecs_usage_and_fields(impl_rva)

        if ecs_hits:
            natives_touching_ecs.add(h)
            # Keep shallowest depth per tag for this native
            best_depth: dict[str, int] = {}
            for tag, _, d in ecs_hits:
                if tag not in best_depth or d < best_depth[tag]:
                    best_depth[tag] = d
            for tag, d in best_depth.items():
                comp_natives[tag][h] = {
                    "name": name,
                    "hash": h,
                    "handler_rva": f"0x{handler_rva:08X}",
                    "impl_rva": f"0x{impl_rva:08X}",
                    "call_depth": d,
                    "source": "discovered_binary_proven" if is_discovered else "catalog",
                }

        for tag, ch, off_v, rw, ftype, mask in fields:
            slot = comp_fields[tag][(ch, off_v, ftype, mask)]
            slot["rw"].add(rw)
            slot["natives"].add(name)

    print(
        f"      Natives touching ECS: {len(natives_touching_ecs):,} / {len(prof_natives):,} "
        f"({time.time() - t0:.2f}s)"
    )

    def serialize_fields(tag: str) -> list[dict[str, Any]]:
        rows: list[dict[str, Any]] = []
        for (ch, off_v, ftype, mask), info in comp_fields.get(tag, {}).items():
            rw_s = "".join(sorted(info["rw"]))  # "R", "W", or "RW"
            nat_list = sorted(info["natives"])
            entry: dict[str, Any] = {
                "path": format_field_path(ch, off_v),
                "pointer_chain": [f"0x{c:X}" for c in ch],
                "offset": f"0x{off_v:X}",
                "offset_dec": off_v,
                "type": ftype,
                "access": rw_s,
                "native_count": len(nat_list),
                "natives": nat_list,
            }
            if mask is not None:
                entry["bitmask"] = f"0x{mask:X}"
            rows.append(entry)
        rows.sort(key=lambda r: (len(r["pointer_chain"]), r["pointer_chain"], r["offset_dec"], r["type"], r.get("bitmask", "")))
        return rows

    # Group fixed-domain accessors by (domain_tag, comp_id)
    fixed_grouped: dict[int, dict[int, dict[str, Any]]] = {
        tag: defaultdict(lambda: {"ptr_rvas": [], "vis_rvas": [], "idx_rvas": [], "backing_pools": set()})
        for tag in ECS_DOMAINS
    }
    for rva, info in sorted(an.fixed_getters.items()):
        bucket = fixed_grouped[info["domain_tag"]][info["comp_id"]]
        if info["kind"] == "pointer_getter":
            bucket["ptr_rvas"].append(f"0x{rva:08X}")
        elif info["kind"] == "visitor_dispatcher":
            bucket["vis_rvas"].append(f"0x{rva:08X}")
        else:
            bucket["idx_rvas"].append(f"0x{rva:08X}")
        if info["backing_pool_rva"] is not None:
            bucket["backing_pools"].add(f"0x{info['backing_pool_rva']:08X}")

    domains_out: dict[str, Any] = {}
    total_unique_fixed = 0
    total_observed_fields = 0

    for domain_tag in sorted(ECS_DOMAINS):
        meta = ECS_DOMAINS[domain_tag]
        dname = meta["name"]
        comps_out: dict[str, Any] = {}
        for comp_id in sorted(fixed_grouped[domain_tag]):
            total_unique_fixed += 1
            bucket = fixed_grouped[domain_tag][comp_id]
            tag = f"{dname}_C{comp_id:02X}"
            nat_recs = sorted(comp_natives.get(tag, {}).values(), key=lambda r: (r["name"], r["hash"]))
            ns_counts = Counter(r["name"].split("::", 1)[0] for r in nat_recs)
            fields_out = serialize_fields(tag)
            total_observed_fields += len(fields_out)
            known = KNOWN_FIXED_COMPONENTS.get(tag, {})
            comps_out[tag] = {
                "tag": tag,
                "entity_domain": dname,
                "domain_id": meta["domain_id"],
                "domain_tag": f"0x{domain_tag:05X}",
                "component_id": comp_id,
                "component_id_hex": f"0x{comp_id:02X}",
                "pool_table_offset": f"0x{comp_id * 16:X}",
                "known_name": known.get("known_name"),
                "notes": known.get("notes"),
                "getter_rvas": bucket["ptr_rvas"],
                "visitor_dispatcher_rvas": bucket["vis_rvas"],
                "pool_index_getter_rvas": bucket["idx_rvas"],
                "backing_pool_rvas": sorted(bucket["backing_pools"]),
                "native_count": len(nat_recs),
                "namespaces": dict(sorted(ns_counts.items(), key=lambda kv: (-kv[1], kv[0]))),
                "natives": nat_recs,
                "observed_field_count": len(fields_out),
                "observed_fields": fields_out,
            }
        domains_out[dname] = {
            **meta,
            "domain_tag": f"0x{domain_tag:05X}",
            "unique_component_count": len(comps_out),
            "pointer_getter_rva_count": sum(len(c["getter_rvas"]) for c in comps_out.values()),
            "visitor_dispatcher_rva_count": sum(len(c["visitor_dispatcher_rvas"]) for c in comps_out.values()),
            "pool_index_getter_rva_count": sum(len(c["pool_index_getter_rvas"]) for c in comps_out.values()),
            "components": comps_out,
        }

    # Group polymorphic getters by global_id
    poly_grouped: dict[int, dict[str, list[str]]] = defaultdict(lambda: {"ptr_rvas": [], "disp_rvas": []})
    for rva, info in sorted(an.poly_getters.items()):
        if info["kind"] == "pointer_getter":
            poly_grouped[info["global_id"]]["ptr_rvas"].append(f"0x{rva:08X}")
        else:
            poly_grouped[info["global_id"]]["disp_rvas"].append(f"0x{rva:08X}")

    poly_out: dict[str, Any] = {}
    for gid in sorted(poly_grouped):
        tag = f"GlobalECS_G{gid:02X}"
        bucket = poly_grouped[gid]
        nat_recs = sorted(comp_natives.get(tag, {}).values(), key=lambda r: (r["name"], r["hash"]))
        ns_counts = Counter(r["name"].split("::", 1)[0] for r in nat_recs)
        fields_out = serialize_fields(tag)
        total_observed_fields += len(fields_out)
        known = KNOWN_POLYMORPHIC_COMPONENTS.get(tag, {})
        mapped_slots = [
            f"{dn}_C{cid:02X}" for dn, cid in sorted(an.global_to_local_evidence.get(gid, set()))
        ]
        poly_out[tag] = {
            "tag": tag,
            "global_component_id": gid,
            "global_component_id_hex": f"0x{gid:02X}",
            "domain_desc_map_offset": f"0x{gid + ECS_GLOBAL_MAP_OFFSET:02X}",
            "known_name": known.get("known_name"),
            "notes": known.get("notes"),
            "mapped_domain_slots": mapped_slots,
            "getter_rvas": bucket["ptr_rvas"],
            "dispatcher_rvas": bucket["disp_rvas"],
            "native_count": len(nat_recs),
            "namespaces": dict(sorted(ns_counts.items(), key=lambda kv: (-kv[1], kv[0]))),
            "natives": nat_recs,
            "observed_field_count": len(fields_out),
            "observed_fields": fields_out,
        }

    payload: dict[str, Any] = {
        "schema": "vise.ecs_components.v1",
        "build": "1.0.2.1",
        "binary": os.path.basename(args.exe),
        "image_base": f"0x{an.image_base:X}",
        "size_of_image": f"0x{an.size_of_image:08X}",
        "coff_timestamp": f"0x{an.timestamp:08X}",
        "generated_by": "scripts/dump-ecs-components.py",
        "architecture": {
            "entity_handle_offset": "0x9C",
            "entity_handle_bits": {
                "slot_index": {"bits": "0..16", "mask": "0x0001FFFF", "max_slots": 131071},
                "domain_id": {"bits": "17..21", "mask": "0x003E0000", "bextr_control": "0x0511", "max_domains": 32},
                "upper_flags_or_gen": {"bits": "22..31", "mask": "0xFFC00000"},
            },
            "unattached_component_sentinel": "0xFFFF",
            "unsupported_domain_map_sentinel": "0xFF",
            "polymorphic_domain_registry": {
                "base_rva": f"0x{ECS_DOMAIN_REGISTRY_RVA:08X}",
                "descriptor_stride": f"0x{ECS_DOMAIN_DESC_STRIDE:X}",
                "fields": {
                    "+0x08": "IComponentPoolManager** pool_managers",
                    "+0x14": "uint32_t components_per_entity",
                    "+0x20": "uint16_t* component_index_table",
                    "+0x30": "ComponentPoolSpan* component_pools (struct { void* base; uint64_t elem_stride; }[])",
                    "+0x38..+0x237": "uint8_t global_to_local_comp[512] (0xFF = unsupported)",
                },
            },
        },
        "summary": {
            "total_catalog_natives_scanned": len(prof_natives),
            "natives_touching_ecs": len(natives_touching_ecs),
            "fixed_domain_total_getter_rvas": len(an.fixed_getters),
            "fixed_domain_pointer_getter_rvas": fixed_ptr_cnt,
            "fixed_domain_visitor_dispatcher_rvas": fixed_vis_cnt,
            "fixed_domain_pool_index_getter_rvas": fixed_idx_cnt,
            "fixed_domain_unique_components": total_unique_fixed,
            "by_domain_unique_components": {
                dname: dinfo["unique_component_count"] for dname, dinfo in domains_out.items()
            },
            "polymorphic_total_rvas": len(an.poly_getters),
            "polymorphic_pointer_getter_rvas": poly_ptr_cnt,
            "polymorphic_event_dispatcher_rvas": poly_disp_cnt,
            "polymorphic_unique_global_ids": len(poly_out),
            "total_observed_struct_fields": total_observed_fields,
        },
        "domains": domains_out,
        "polymorphic_components": poly_out,
    }

    out_path = Path(args.out_json)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2)
        f.write("\n")

    print(
        f"[4/4] Wrote {out_path} ({out_path.stat().st_size:,} bytes) in {time.time() - t0:.2f}s"
    )
    print(
        f"      Unique fixed components: {total_unique_fixed} "
        f"(CVehicleECS={domains_out['CVehicleECS']['unique_component_count']}, "
        f"CPedECS={domains_out['CPedECS']['unique_component_count']}, "
        f"CObjectECS={domains_out['CObjectECS']['unique_component_count']})"
    )
    print(
        f"      Unique polymorphic global IDs: {len(poly_out)} | "
        f"Total observed struct fields: {total_observed_fields:,}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
