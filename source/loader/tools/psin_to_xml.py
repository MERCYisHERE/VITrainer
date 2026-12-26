#!/usr/bin/env python3
"""Decode GTA VI 1.0.2.1 PSIN metadata blobs (LSCH and PMAP) to XML.

Standard library only. Chunk walk, CHKS (seed 0x3FAC7125), LRSC counts,
LSCH/LENM records, and the PSCH byte-swap follow the 1.0.2.1 layout notes.
"""

from __future__ import annotations

import argparse
import json
import mmap
import struct
import sys
import zlib
from pathlib import Path
from xml.sax.saxutils import escape

BLOCK_BYTES = 65536
MAX_BYTES = 32 * 1024 * 1024
SCAN_BLOCK = 4 * 1024 * 1024
PAGE = 4096
CHKS_SEED = 0x3FAC7125
MARKER_HASH = 0x1000

LOCAL_TAGS = ("PSIN", "LSCH", "LENM", "LSNS", "LGID", "LRSC", "CHKS")
PORTABLE_TAGS = ("PSIN", "PMAP", "PSCH", "PSIG", "STNS", "CHKS")

DIRECT_REMAP = {
    0x00: 0x01, 0x01: 0x10, 0x02: 0x11, 0x03: 0x12, 0x04: 0x13, 0x05: 0x14,
    0x06: 0x15, 0x07: 0x21, 0x08: 0x00, 0x09: 0x00, 0x0A: 0x00, 0x11: 0x36,
    0x12: 0x38, 0x13: 0x31, 0x14: 0x33, 0x15: 0x34, 0x16: 0x35, 0x17: 0x36,
    0x18: 0x38, 0x19: 0x22, 0x1A: 0x02, 0x1B: 0x03, 0x1C: 0x16, 0x1D: 0x17,
    0x1E: 0x20, 0x1F: 0x16, 0x20: 0x17, 0x21: 0x23, 0x22: 0x08, 0x23: 0x30,
    0x24: 0x34, 0x25: 0x39, 0x27: 0x0D, 0x28: 0x32, 0xC8: 0x44, 0xC9: 0x49,
    0xCA: 0x5C, 0xCB: 0x52, 0xCC: 0x73, 0xCD: 0x75, 0xCE: 0x71,
}
INDEXED_REMAP = {
    0x0B: bytes([0x40, 0x42, 0x42, 0x44, 0x45, 0x47, 0x49, 0x4A, 0x4A, 0x4A, 0x4B, 0x4D, 0x4D, 0x4E, 0x4F, 0x4F]),
    0x0C: bytes([0x05, 0x07, 0x07, 0x07, 0x07, 0x0C, 0x0A]),
    0x0D: bytes([0x52, 0x53, 0x50, 0x58, 0x50, 0x56, 0x5A, 0x5A, 0x5A, 0x00, 0x5C, 0x54, 0x5E]),
    0x0E: bytes([0x69, 0x62, 0x61, 0x60]),
    0x0F: bytes([0x65, 0x64, 0x63, 0x67, 0x68]),
    0x10: bytes([0x00, 0x71, 0x73, 0x75]),
    0x26: bytes([0x76, 0x77]),
}

READ_AS = {
    0x01: ("bool", 1), 0x02: ("i8", 1), 0x03: ("u8", 1), 0x08: ("u8", 1),
    0x0A: ("u16", 2), 0x0C: ("u32", 4), 0x0D: ("u32", 4),
    0x10: ("i8", 1), 0x11: ("u8", 1), 0x12: ("i16", 2), 0x13: ("u16", 2),
    0x14: ("i32", 4), 0x15: ("u32", 4), 0x16: ("i16", 2), 0x17: ("u16", 2),
    0x20: ("u32", 4), 0x21: ("f32", 4), 0x22: ("f32", 4), 0x23: ("f32", 4),
    0x30: ("vec2", 8), 0x31: ("vec4", 16), 0x32: ("vec3", 12),
    0x33: ("vec4", 16), 0x34: ("vec4", 16), 0x35: ("vec4", 16),
    0x36: ("vec3", 12), 0x38: ("vec4", 16), 0x39: ("mat34", 48),
    0x05: ("struct", 8), 0x07: ("struct", 8),
    0x40: ("string", 8), 0x42: ("string", 8), 0x44: ("string", 8),
    0x45: ("string", 8), 0x47: ("string", 8),
    0x49: ("hash", 4), 0x4A: ("hash", 4), 0x4B: ("hash", 8),
    0x4D: ("hash", 8), 0x4E: ("hash", 8), 0x4F: ("hash", 8),
    0x52: ("array", 16), 0x53: ("array", 16), 0x50: ("array", 16),
    0x54: ("array", 16), 0x56: ("array", 16), 0x58: ("array", 16),
    0x5A: ("array", 16), 0x5C: ("ptr_array", 16), 0x5E: ("ptr_array", 16),
    0x62: ("enum", 4), 0x60: ("enum", 4), 0x61: ("enum", 4), 0x69: ("enum", 4),
    0x63: ("bitset", 8), 0x64: ("bitset", 8), 0x65: ("bitset", 8),
    0x67: ("bitset", 8), 0x68: ("bitset", 8),
    0x71: ("map", 24), 0x73: ("map", 24), 0x75: ("map", 24),
    0x76: ("u64", 8), 0x77: ("u64", 8),
}


def u16(b, o):
    return struct.unpack_from("<H", b, o)[0]


def u32(b, o):
    return struct.unpack_from("<I", b, o)[0]


def i32(b, o):
    return struct.unpack_from("<i", b, o)[0]


def u64(b, o):
    return struct.unpack_from("<Q", b, o)[0]


def i64(b, o):
    return struct.unpack_from("<q", b, o)[0]


def be_u16(b, o):
    return struct.unpack_from(">H", b, o)[0]


def be_u32(b, o):
    return struct.unpack_from(">I", b, o)[0]


def be_u64(b, o):
    return struct.unpack_from(">Q", b, o)[0]


def align16(n):
    return (n + 0x0F) & ~0x0F


def hex32(n):
    return f"0x{n & 0xFFFFFFFF:08X}"


def remap_type(disk, selector):
    selector &= 0x3F
    if disk in INDEXED_REMAP:
        table = INDEXED_REMAP[disk]
        return table[selector] if selector < len(table) else 0
    return DIRECT_REMAP.get(disk, 0)


def type_name(runtime):
    return READ_AS.get(runtime, (f"t{runtime:02X}", 0))[0]


def type_width(runtime):
    return READ_AS.get(runtime, ("raw", 0))[1]


def zlib_header(b0, b1):
    return (b0 & 15) == 8 and (b0 >> 4) <= 7 and ((b0 << 8) + b1) % 31 == 0 and (b1 & 32) == 0


def chks_hash(data, trailer):
    h = CHKS_SEED
    for i, byte in enumerate(data):
        add = 0 if trailer + 8 <= i < trailer + 16 else (byte if byte < 128 else byte - 256)
        h = (h + add) & 0xFFFFFFFF
        h = (h + ((h << 10) & 0xFFFFFFFF)) & 0xFFFFFFFF
        h ^= (h >> 6)
    h = (h + ((h << 3) & 0xFFFFFFFF)) & 0xFFFFFFFF
    h ^= (h >> 11)
    h = (h + ((h << 15) & 0xFFFFFFFF)) & 0xFFFFFFFF
    return h


def _tag(data, pos):
    raw = data[pos:pos + 4]
    try:
        text = raw.decode("ascii")
    except UnicodeDecodeError:
        return None
    if len(text) != 4 or not text.isalpha():
        return None
    return text


def walk_chunks(data):
    """Return (sections, total) or (None, code). code -1 is short, 0 is not a blob."""
    if len(data) < 8 or data[:4] != b"PSIN":
        return None, 0
    pos = 0
    sections = []
    second = None
    while pos + 8 <= len(data):
        tag = _tag(data, pos)
        if tag is None:
            return None, 0
        length = be_u32(data, pos + 4)
        if length < 8 or pos + length > len(data) or length > MAX_BYTES:
            if pos + 8 <= len(data) and (length < 8 or pos + length > len(data)):
                return None, -1 if pos + length > len(data) else 0
            return None, 0
        sections.append((tag, pos, length))
        if second is None and pos != 0:
            second = tag
        pos += length
        if tag == "CHKS":
            break
        if len(sections) > 16:
            return None, 0
    else:
        return None, -1
    if not sections or sections[-1][0] != "CHKS" or sections[-1][2] != 20:
        return None, -1 if sections and sections[-1][0] != "CHKS" else 0
    if second not in ("LSCH", "PMAP"):
        return None, 0
    expect = LOCAL_TAGS if second == "LSCH" else PORTABLE_TAGS
    names = [s[0] for s in sections]
    idx = 0
    for name in names:
        if idx < len(expect) and name == expect[idx]:
            idx += 1
    if idx != len(expect):
        return None, 0
    if pos != len(data) and not any(s[0] == "CHKS" for s in sections):
        return None, -1
    return sections, pos


def required_length(data):
    sections, total = walk_chunks(data)
    if sections is None:
        return total
    return total


def verify_chks(data):
    sections, total = walk_chunks(data)
    if sections is None or total != len(data):
        return None
    trailer = sections[-1][1]
    if be_u32(data, trailer + 8) != len(data):
        return None
    stored = be_u32(data, trailer + 12)
    if chks_hash(data, trailer) != stored:
        return None
    return {
        "sections": sections,
        "length": len(data),
        "checksum": stored,
        "platform": be_u32(data, trailer + 16),
    }


def section_map(sections):
    out = {}
    for tag, off, length in sections:
        out.setdefault(tag, (off, length))
    return out


def parse_lsch(data, off, length, struct_count):
    payload = off + 8
    structs = []
    cursor = payload
    for _ in range(struct_count):
        if cursor + 0x20 > off + length:
            break
        name = u32(data, cursor)
        aux = u32(data, cursor + 4)
        size = u32(data, cursor + 0x18)
        members_n = u16(data, cursor + 0x1E)
        structs.append({
            "hash": name, "aux": aux, "size": size, "member_count": members_n,
            "members_at": None, "members": [],
        })
        cursor += 0x20
    for st in structs:
        st["members_at"] = cursor
        raw = []
        for _ in range(st["member_count"]):
            if cursor + 0x10 > len(data):
                break
            raw.append({
                "hash": u32(data, cursor),
                "offset": u32(data, cursor + 4),
                "type": data[cursor + 8],
                "subtype": data[cursor + 9],
                "packed": u16(data, cursor + 0x0A),
                "extra": u32(data, cursor + 0x0C),
            })
            cursor += 0x10
        st["members"] = [m for m in raw if m["hash"] >= MARKER_HASH]
    return structs


def parse_lenm(data, off, length, enum_count):
    cursor = off + 8
    enums = []
    for _ in range(enum_count):
        if cursor + 0x18 > off + length and cursor + 0x18 > len(data):
            break
        if cursor + 0x18 > len(data):
            break
        enums.append({
            "hash": u32(data, cursor),
            "aux": u32(data, cursor + 4),
            "count": u16(data, cursor + 0x10),
            "values": [],
        })
        cursor += 0x18
    for en in enums:
        vals = []
        for _ in range(en["count"]):
            if cursor + 0x10 > len(data):
                break
            vals.append({"value": i64(data, cursor), "hash": u32(data, cursor + 8)})
            cursor += 0x10
        en["values"] = vals
    return enums


def _disk_member(buf, at):
    disk = buf[at + 4]
    sel = buf[at + 5]
    offset = ((sel >> 6) << 16) | be_u16(buf, at + 6)
    runtime = remap_type(disk, sel)
    if (disk | 2) == 0x0E:
        extra = be_u32(buf, at + 8)
        extra_lo = extra & 0xFFFF
        extra_hi = (extra >> 16) & 0xFFFF
    else:
        extra_lo = be_u16(buf, at + 8)
        extra_hi = be_u16(buf, at + 0x0A)
        extra = extra_lo | (extra_hi << 16)
    subtype = 0
    packed = 0
    nibble = runtime >> 4
    if nibble == 0 and runtime == 5:
        pass
    elif nibble in (4, 8):
        subtype = buf[at + 0x0A] if (disk | 2) != 0x0E else (extra & 0xFF)
    elif nibble == 5:
        word = extra_hi if (disk | 2) != 0x0E else (extra >> 16)
        subtype = (word >> 12) & 0xF
        packed = word & 0xFFF
    elif nibble == 6 and runtime in range(0x63, 0x69):
        packed = extra_lo
    elif nibble == 7:
        extra = extra_lo
    return {
        "hash": be_u32(buf, at),
        "offset": offset,
        "type": runtime,
        "subtype": subtype,
        "packed": packed,
        "extra": extra,
    }


def parse_psch(data, off, length, psig):
    count = be_u32(data, off + 8)
    structs = []
    enums = []
    aux_i = 0
    for i in range(count):
        dir_at = off + 0x0C + i * 8
        if dir_at + 8 > off + length:
            break
        key = be_u32(data, dir_at)
        def_off = be_u32(data, dir_at + 4)
        at = off + def_off
        if at >= off + length or at >= len(data):
            continue
        kind = data[at]
        aux = psig[aux_i] if aux_i < len(psig) else 0
        aux_i += 1
        if kind == 0:
            member_n = be_u16(data, at + 2)
            size = be_u32(data, at + 4)
            members = []
            mcur = at + 0x0C
            for _ in range(member_n):
                if mcur + 0x0C > len(data):
                    break
                members.append(_disk_member(data, mcur))
                mcur += 0x0C
            structs.append({
                "hash": key, "aux": aux, "size": size, "member_count": member_n,
                "members": [m for m in members if m["hash"] >= MARKER_HASH],
            })
        elif kind == 1:
            nval = be_u16(data, at + 2)
            vals = []
            vcur = at + 4
            for _ in range(nval):
                if vcur + 0x10 > len(data):
                    break
                vals.append({"hash": be_u32(data, vcur), "value": be_u64(data, vcur + 8)})
                # file stores name then value; runtime value is the u64, name is the u32
                vals[-1] = {"value": struct.unpack(">q", data[vcur + 8:vcur + 16])[0], "hash": be_u32(data, vcur)}
                vcur += 0x10
            enums.append({"hash": key, "aux": aux, "count": nval, "values": vals})
    return structs, enums


def infer_schema_count(payload):
    best = 0
    limit = min(len(payload) // 16, 4096)
    for n in range(limit, 0, -1):
        start = align16(n * 0x10)
        if start > len(payload):
            continue
        cursor = start
        ok = True
        for i in range(n):
            rec = i * 0x10
            if u64(payload, rec + 8) != 0xAAAAAAAAAAAAAAAA:
                ok = False
                break
            size = u32(payload, rec + 4)
            if size > 1 << 20:
                ok = False
                break
            cursor += align16(size)
            if cursor > len(payload):
                ok = False
                break
        if ok and cursor == len(payload):
            return n
        if ok and len(payload) - cursor < 16:
            best = max(best, n)
            return n
    return best


def parse_schema_rows(data, off, length, count):
    payload = memoryview(data)[off + 8:off + length]
    if count <= 0:
        count = infer_schema_count(payload)
    rows = []
    cursor = align16(count * 0x10)
    for i in range(count):
        rec = i * 0x10
        if rec + 0x10 > len(payload):
            break
        size = u32(payload, rec + 4)
        inst = bytes(payload[cursor:cursor + size]) if cursor + size <= len(payload) else b""
        rows.append({
            "hash": u32(payload, rec),
            "size": size,
            "instance": inst,
            "instance_at": cursor,
        })
        cursor += align16(size)
    return rows


def extract_strings(blob):
    found = []
    cur = []
    for b in blob:
        if 32 <= b < 127:
            cur.append(chr(b))
        else:
            if len(cur) >= 4:
                found.append("".join(cur))
            cur = []
    if len(cur) >= 4:
        found.append("".join(cur))
    return found


def string_table_bytes(data, sec):
    if not sec:
        return b""
    off, length = sec
    payload = data[off + 8:off + length]
    if len(payload) < 12:
        return payload
    nbytes = u32(payload, 8)
    return payload[12:12 + nbytes]


def load_dict(path):
    if not path:
        return {}
    with open(path, "r", encoding="utf-8") as fh:
        raw = json.load(fh)
    out = {}

    def take(mapping):
        if not isinstance(mapping, dict):
            return
        sample = list(mapping.values())[:8]
        if sample and all(isinstance(v, str) for v in sample):
            for key, val in mapping.items():
                if not isinstance(key, str) or not isinstance(val, str):
                    continue
                token = key[2:] if key.lower().startswith("0x") else key
                try:
                    out[int(token, 16)] = val
                except ValueError:
                    continue
            return
        for val in mapping.values():
            if isinstance(val, dict):
                take(val)

    if isinstance(raw, dict):
        take(raw)
    return out


def resolve(names, value):
    if names and value in names:
        text = names[value]
        safe = "".join(ch if ch.isalnum() or ch in "._-" else "_" for ch in text)
        if safe and safe[0].isalpha():
            return safe
        return "_" + safe if safe else hex32(value).replace("0x", "_0x")
    return f"_0x{value & 0xFFFFFFFF:08X}"


def _read_value(kind, inst, offset, width):
    if offset + max(width, 1) > len(inst):
        return None
    if kind == "bool":
        return "true" if inst[offset] else "false"
    if kind == "i8":
        v = inst[offset]
        return str(v - 256 if v >= 128 else v)
    if kind == "u8":
        return str(inst[offset])
    if kind == "i16":
        return str(struct.unpack_from("<h", inst, offset)[0])
    if kind == "u16":
        return str(u16(inst, offset))
    if kind == "i32":
        return str(i32(inst, offset))
    if kind in ("u32", "hash"):
        return hex32(u32(inst, offset)) if kind == "hash" else str(u32(inst, offset))
    if kind == "f32":
        return repr(struct.unpack_from("<f", inst, offset)[0])
    if kind == "vec2":
        vals = struct.unpack_from("<2f", inst, offset)
        return " ".join(repr(v) for v in vals)
    if kind == "vec3":
        vals = struct.unpack_from("<3f", inst, offset)
        return " ".join(repr(v) for v in vals)
    if kind == "vec4":
        vals = struct.unpack_from("<4f", inst, offset)
        return " ".join(repr(v) for v in vals)
    if kind == "u64":
        return hex(u64(inst, offset))
    if kind == "bitset":
        chunk = inst[offset:offset + (width or 8)]
        return "0x" + chunk[::-1].hex()
    return None


def _encoded_target(qword, rows):
    index = qword & 0xFFFFF
    byte_off = (qword >> 20) & 0xFFFFFFFFF
    if index == 0 or index > len(rows):
        return None
    row = rows[index - 1]
    return row, byte_off


def emit_members(lines, indent, members, inst, structs_by, enums_by, names, rows, depth):
    ordered = sorted(members, key=lambda m: (m["offset"], m["hash"]))
    for idx, member in enumerate(ordered):
        nxt = ordered[idx + 1]["offset"] if idx + 1 < len(ordered) else len(inst)
        kind, width = READ_AS.get(member["type"], (f"t{member['type']:02X}", 0))
        if width <= 0:
            width = max(0, nxt - member["offset"])
        name = resolve(names, member["hash"])
        attrs = [
            f'name="{escape(name)}"',
            f'vi_hash="{hex32(member["hash"])}"',
            f'vi_type="{kind}"',
            f'offset="{member["offset"]}"',
        ]
        if kind == "bitset":
            attrs.append('hex="1"')
        pad = "  " * indent
        if kind == "enum":
            raw = u32(inst, member["offset"]) if member["offset"] + 4 <= len(inst) else 0
            en = enums_by.get(member["extra"])
            label = None
            if en:
                for val in en["values"]:
                    if (val["value"] & 0xFFFFFFFF) == raw or val["value"] == raw:
                        label = resolve(names, val["hash"])
                        break
            attrs.append(f'enum="{escape(resolve(names, member["extra"]))}"')
            text = label if label else str(raw)
            lines.append(f"{pad}<field {' '.join(attrs)}>{escape(text)}</field>")
            continue
        if kind == "struct" and depth < 4:
            target = structs_by.get(member["extra"])
            attrs.append(f'struct="{escape(resolve(names, member["extra"]))}"')
            nested = inst[member["offset"]:member["offset"] + (target["size"] if target else width)]
            if target and member["offset"] + target["size"] <= len(inst) + 8:
                lines.append(f"{pad}<field {' '.join(attrs)}>")
                blob = inst[member["offset"]:]
                emit_members(lines, indent + 1, target["members"], blob, structs_by, enums_by, names, rows, depth + 1)
                lines.append(f"{pad}</field>")
                continue
            shown = _read_value("u64", inst, member["offset"], 8) or ""
            lines.append(f"{pad}<field {' '.join(attrs)}>{escape(shown)}</field>")
            continue
        if member["type"] in range(0x50, 0x5F) and member["offset"] + 8 <= len(inst):
            slot = 8 if member["type"] in (0x5C, 0x5E) and member["offset"] + 16 <= len(inst) else 0
            qword = u64(inst, member["offset"] + slot)
            found = _encoded_target(qword, rows)
            attrs.append(f'ptr="{qword:#x}"')
            if found and found[0]["hash"] in structs_by and depth < 4:
                lines.append(f"{pad}<field {' '.join(attrs)}>")
                lines.append(f"{pad}</field>")
                continue
        if kind == "hash":
            hv = u32(inst, member["offset"]) if member["offset"] + 4 <= len(inst) else 0
            attrs.append(f'resolved="{escape(resolve(names, hv))}"')
            lines.append(f"{pad}<field {' '.join(attrs)}>{hex32(hv)}</field>")
            continue
        if kind == "string":
            if width >= 8 and member["offset"] + 8 <= len(inst):
                raw = u64(inst, member["offset"])
                lines.append(f"{pad}<field {' '.join(attrs)}>{raw:#x}</field>")
            elif member["offset"] + 4 <= len(inst):
                hv = u32(inst, member["offset"])
                lines.append(f"{pad}<field {' '.join(attrs)} resolved=\"{escape(resolve(names, hv))}\">{hex32(hv)}</field>")
            else:
                lines.append(f"{pad}<field {' '.join(attrs)}/>")
            continue
        text = _read_value(kind, inst, member["offset"], width)
        if text is None:
            chunk = inst[member["offset"]:member["offset"] + max(width, 0)]
            text = chunk.hex()
            attrs.append('hex="1"')
        lines.append(f"{pad}<field {' '.join(attrs)}>{escape(text)}</field>")


def decode_blob(data, names=None):
    info = verify_chks(data)
    if not info:
        raise ValueError("CHKS verification failed")
    names = names or {}
    secs = section_map(info["sections"])
    strings = []
    for key in ("LSNS", "STNS", "STDN"):
        strings.extend(extract_strings(string_table_bytes(data, secs.get(key))))
    if "LSCH" in secs:
        lr = secs["LRSC"]
        base = lr[0] + 8
        struct_n = u16(data, base + 0x38)
        enum_n = u16(data, base + 0x3A)
        schema_n = u16(data, base + 0x3C)
        lo, ll = secs["LSCH"]
        eo, el = secs["LENM"]
        structs = parse_lsch(data, lo, ll, struct_n)
        enums = parse_lenm(data, eo, el, enum_n)
        po, pl = secs["PSIN"]
        rows = parse_schema_rows(data, po, pl, schema_n)
        layout = "LSCH"
    else:
        po, pl = secs["PSIN"]
        so, sl = secs["PSCH"]
        psig = []
        if "PSIG" in secs:
            go, gl = secs["PSIG"]
            raw = data[go + 8:go + gl]
            psig = [u32(raw, i) for i in range(0, len(raw) - 3, 4)]
        structs, enums = parse_psch(data, so, sl, psig)
        rows = parse_schema_rows(data, po, pl, 0)
        layout = "PMAP"
    return {
        "layout": layout,
        "platform": info["platform"],
        "checksum": info["checksum"],
        "structs": structs,
        "enums": enums,
        "rows": rows,
        "strings": strings,
        "names": names,
    }


def to_xml(decoded, file_offset=None):
    names = decoded["names"]
    structs_by = {s["hash"]: s for s in decoded["structs"]}
    enums_by = {e["hash"]: e for e in decoded["enums"]}
    lines = ['<?xml version="1.0" encoding="utf-8"?>']
    off = "" if file_offset is None else f' offset="{file_offset:#x}"'
    lines.append(
        f'<PSIN layout="{decoded["layout"]}" platform="{hex32(decoded["platform"])}"{off}>'
    )
    for row in decoded["rows"]:
        st = structs_by.get(row["hash"])
        sname = resolve(names, row["hash"])
        lines.append(
            f'  <struct name="{escape(sname)}" vi_hash="{hex32(row["hash"])}" size="{row["size"]}">'
        )
        if st:
            emit_members(lines, 2, st["members"], row["instance"], structs_by, enums_by, names, decoded["rows"], 0)
        lines.append("  </struct>")
    lines.append("</PSIN>")
    return "\n".join(lines) + "\n"


def catalog_from(decoded, into):
    names = decoded["names"]
    for st in decoded["structs"]:
        slot = into["structs"].setdefault(st["hash"], {
            "hash": hex32(st["hash"]),
            "name": resolve(names, st["hash"]),
            "size": st["size"],
            "members": [],
        })
        seen = {(m["hash"], m["offset"]) for m in slot["members"]}
        for member in st["members"]:
            key = (member["hash"], member["offset"])
            if key in seen:
                continue
            seen.add(key)
            kind = type_name(member["type"])
            rec = {
                "hash": hex32(member["hash"]),
                "name": resolve(names, member["hash"]),
                "offset": member["offset"],
                "type": kind,
                "runtime": member["type"],
                "extra": hex32(member["extra"]),
            }
            slot["members"].append(rec)
            into["members"].setdefault(member["hash"], {
                "hash": hex32(member["hash"]),
                "name": resolve(names, member["hash"]),
                "types": [],
            })
            if kind not in into["members"][member["hash"]]["types"]:
                into["members"][member["hash"]]["types"].append(kind)
            into["types"].add(kind)
            into["offsets"].add(member["offset"])
            if kind == "bitset":
                into["bitsets"].setdefault(member["hash"], rec)
    for en in decoded["enums"]:
        slot = into["enums"].setdefault(en["hash"], {
            "hash": hex32(en["hash"]),
            "name": resolve(names, en["hash"]),
            "values": [],
        })
        have = {v["hash"] for v in slot["values"]}
        for val in en["values"]:
            if val["hash"] in have:
                continue
            have.add(val["hash"])
            slot["values"].append({
                "value": val["value"],
                "hash": hex32(val["hash"]),
                "name": resolve(names, val["hash"]),
            })
    for text in decoded["strings"]:
        if text not in into["strings_seen"]:
            into["strings_seen"].add(text)
            into["strings"].append(text)


def fresh_catalog():
    return {
        "structs": {},
        "members": {},
        "enums": {},
        "bitsets": {},
        "types": set(),
        "offsets": set(),
        "strings": [],
        "strings_seen": set(),
        "blobs": 0,
    }


def catalog_json(cat, source):
    return {
        "source": source,
        "blob_count": cat["blobs"],
        "unique_struct_count": len(cat["structs"]),
        "unique_member_count": len(cat["members"]),
        "unique_enum_count": len(cat["enums"]),
        "types": sorted(cat["types"]),
        "offsets": sorted(cat["offsets"]),
        "structs": sorted(cat["structs"].values(), key=lambda s: s["hash"]),
        "members": sorted(cat["members"].values(), key=lambda s: s["hash"]),
        "enums": sorted(cat["enums"].values(), key=lambda s: s["hash"]),
        "bitsets": sorted(cat["bitsets"].values(), key=lambda s: s["hash"]),
        "strings": cat["strings"],
    }


def _probe_psin(buf, page):
    if page + 6 > len(buf) or not zlib_header(buf[page], buf[page + 1]):
        return False
    dec = zlib.decompressobj()
    try:
        out = dec.decompress(buf[page:page + PAGE], 4)
    except zlib.error:
        return False
    return out.startswith(b"PSIN")


def inflate_at(mm, offset, maximum):
    if offset < 0 or offset + 6 > len(mm) or not zlib_header(mm[offset], mm[offset + 1]):
        return None
    dec = zlib.decompressobj()
    out = bytearray()
    pos = offset
    limit = min(len(mm), offset + maximum + 1024 * 1024)
    try:
        while pos < limit and not dec.eof:
            step = min(65536, limit - pos)
            chunk = mm[pos:pos + step]
            out += dec.decompress(chunk)
            if len(out) > maximum:
                return None
            if dec.eof:
                packed = (pos - offset) + step - len(dec.unused_data)
                if len(out) < 8 or packed <= 0:
                    return None
                return bytes(out), packed
            pos += step
    except zlib.error:
        return None
    return None


def _zero(mm, start, end):
    if start < 0 or end < start or end - start > 15 or end > len(mm):
        return False
    return all(b == 0 for b in mm[start:end])


def recover_at(mm, offset):
    inflated = inflate_at(mm, offset, MAX_BYTES)
    if not inflated:
        return None
    block, packed = inflated
    data = bytearray()
    is_raw = False
    while True:
        data += block
        required = required_length(bytes(data))
        if is_raw and required > 0 and required < len(data):
            del data[required:]
        if required == 0 or (required > 0 and len(data) >= required) or len(block) != BLOCK_BYTES:
            break
        end = offset + packed
        nxt = (end + 15) & ~15
        if _zero(mm, end, nxt):
            follow = inflate_at(mm, nxt, MAX_BYTES - len(data))
            if follow:
                offset = nxt
                block, packed = follow
                is_raw = False
                continue
        if nxt >= len(mm) or len(data) > MAX_BYTES - BLOCK_BYTES:
            break
        take = min(BLOCK_BYTES, len(mm) - nxt)
        block = bytes(mm[nxt:nxt + take])
        packed = take
        offset = nxt
        is_raw = True
    blob = bytes(data)
    if verify_chks(blob) is None:
        return None
    return blob


def find_candidates(path, limit=None):
    found = []
    with open(path, "rb") as fh:
        mm = mmap.mmap(fh.fileno(), 0, access=mmap.ACCESS_READ)
        try:
            end = len(mm)
            position = 0
            while position < end:
                count = min(SCAN_BLOCK, end - position)
                window = mm[position:position + count]
                page = 0
                while page + 20 < count:
                    if zlib_header(window[page], window[page + 1]) and _probe_psin(window, page):
                        found.append(position + page)
                        if limit and len(found) >= limit:
                            return found
                    page += PAGE
                position += SCAN_BLOCK
        finally:
            mm.close()
    return found


def decode_rpf(path, out_dir, schema_path, dict_path=None, limit=None):
    names = load_dict(dict_path) if dict_path else {}
    out = Path(out_dir)
    out.mkdir(parents=True, exist_ok=True)
    cat = fresh_catalog()
    candidates = find_candidates(path, limit=limit)
    written = 0
    with open(path, "rb") as fh:
        mm = mmap.mmap(fh.fileno(), 0, access=mmap.ACCESS_READ)
        try:
            for offset in candidates:
                if limit and written >= limit:
                    break
                blob = recover_at(mm, offset)
                if blob is None:
                    continue
                decoded = decode_blob(blob, names)
                xml = to_xml(decoded, offset)
                target = out / f"psin_{offset:08X}.xml"
                target.write_text(xml, encoding="utf-8")
                catalog_from(decoded, cat)
                cat["blobs"] += 1
                written += 1
                if written % 100 == 0:
                    print(f"decoded {written}", file=sys.stderr)
        finally:
            mm.close()
    payload = catalog_json(cat, str(path))
    Path(schema_path).parent.mkdir(parents=True, exist_ok=True)
    with open(schema_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, separators=(",", ":"))
    print(
        f"blobs={cat['blobs']} structs={len(cat['structs'])} "
        f"members={len(cat['members'])} enums={len(cat['enums'])} candidates={len(candidates)}"
    )
    return cat


def _pick_dict(explicit):
    if explicit:
        return explicit
    for candidate in (
        Path(r"D:\Temp\gta6-decoded-xmls\joaat_dict.json"),
        Path(r"D:\Temp\gta6-decoded-xmls\joaat_massive_dict.json"),
    ):
        if candidate.is_file():
            return str(candidate)
    return None


def main(argv=None):
    parser = argparse.ArgumentParser(description="Decode PSIN metadata blobs to XML")
    sub = parser.add_subparsers(dest="cmd", required=True)

    dec = sub.add_parser("decode-rpf")
    dec.add_argument("rpf_path")
    dec.add_argument("--out-xml-dir", required=True)
    dec.add_argument("--out-schema-json", required=True)
    dec.add_argument("--dict")
    dec.add_argument("--limit", type=int)

    one = sub.add_parser("decode-blob")
    one.add_argument("psin_file")
    one.add_argument("--dict")

    args = parser.parse_args(argv)
    if args.cmd == "decode-blob":
        data = Path(args.psin_file).read_bytes()
        names = load_dict(_pick_dict(args.dict))
        sys.stdout.write(to_xml(decode_blob(data, names)))
        return 0
    decode_rpf(args.rpf_path, args.out_xml_dir, args.out_schema_json, _pick_dict(args.dict), args.limit)
    return 0


if __name__ == "__main__":
    sys.exit(main())
