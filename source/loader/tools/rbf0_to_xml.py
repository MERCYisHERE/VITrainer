#!/usr/bin/env python3
"""Decode GTA VI 1.0.2.1 RBF0 binary XML to text XML.

Two layouts show up in data.rpf:

* v1 (838 blobs): magic, then ``FB FF``, u16 version ``1``, u16 flags ``0``.
  The root name follows with no descriptor byte. Scalar payloads are 8 bytes
  (int64, or a u32 tag beside an f32).
* classic (2 blobs): CodeWalker-style records straight after the magic.
  Scalars are 4 bytes. A short ``FF`` tail after the root close is padding.

Record opcodes match the descriptor table used by RAGE RBF: a new name is
stored the first time an index equals the table length. ``FF FF`` closes a
node, ``FD FF`` plus an i32 length is raw text. Types are struct ``0x00``,
int ``0x10``, bool ``0x20`` / ``0x30``, float ``0x40``, vec3 ``0x50``,
string ``0x60``. Every read is bounds-checked. A decode is accepted only
when the root close lands on the end of the buffer, or on an all-``FF`` tail.
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from collections import Counter
from pathlib import Path
from xml.etree.ElementTree import Element, SubElement, indent, tostring
MAGIC = b"RBF0"
V1_MARK = b"\xfb\xff"
MAX_BYTES = 16 * 1024 * 1024
MAX_NAME = 4096
MAX_TEXT = 8 * 1024 * 1024
MAX_PENDING = 100000

TYPE_STRUCT = 0x00
TYPE_INT = 0x10
TYPE_BOOL_TRUE = 0x20
TYPE_BOOL_FALSE = 0x30
TYPE_FLOAT = 0x40
TYPE_VEC3 = 0x50
TYPE_STRING = 0x60
OP_BYTES = 0xFD
OP_CLOSE = 0xFF


class RbfError(ValueError):
    """The buffer is not a complete, in-bounds RBF0 document."""


class _Reader:
    def __init__(self, data: bytes):
        if len(data) > MAX_BYTES:
            raise RbfError(f"buffer {len(data)} exceeds {MAX_BYTES}")
        self.data = data
        self.pos = 0
        self.size = len(data)

    def need(self, count: int) -> None:
        if count < 0 or self.pos + count > self.size:
            raise RbfError(f"need {count} bytes at {self.pos}, size {self.size}")

    def u8(self) -> int:
        self.need(1)
        value = self.data[self.pos]
        self.pos += 1
        return value

    def u16(self) -> int:
        self.need(2)
        value = struct.unpack_from("<H", self.data, self.pos)[0]
        self.pos += 2
        return value

    def i32(self) -> int:
        self.need(4)
        value = struct.unpack_from("<i", self.data, self.pos)[0]
        self.pos += 4
        return value

    def raw(self, count: int) -> bytes:
        self.need(count)
        value = self.data[self.pos:self.pos + count]
        self.pos += count
        return value

    def f32(self) -> float:
        self.need(4)
        value = struct.unpack_from("<f", self.data, self.pos)[0]
        self.pos += 4
        return value


class _Node:
    def __init__(self, name: str):
        self.name = name
        self.attrs: list[tuple[str, str]] = []
        self.kids: list[object] = []
        self.pending = 0
        self.text_parts: list[str] = []

    def add(self, item: object, named: str | None) -> None:
        if isinstance(item, _Node):
            if self.pending:
                self.pending -= 1
            self.kids.append((item.name, item))
            return
        if self.pending > 0:
            self.pending -= 1
            if named is None:
                raise RbfError("unnamed value used as an attribute")
            self.attrs.append((named, _as_text(item)))
            return
        if named is None:
            self.text_parts.append(_as_text(item))
            return
        self.kids.append((named, item))


def _as_text(item: object) -> str:
    if isinstance(item, str):
        return item
    if isinstance(item, bool):
        return "true" if item else "false"
    if isinstance(item, int):
        return str(item)
    if isinstance(item, float):
        return repr(item)
    if isinstance(item, tuple) and item and item[0] == "float":
        tag, value = item[1], item[2]
        text = repr(value)
        if tag:
            return f"{tag:08X}:{text}"
        return text
    if isinstance(item, tuple) and item and item[0] == "vec3":
        return " ".join(repr(part) for part in item[1])
    raise RbfError(f"cannot format {type(item).__name__}")


def _decode_text(raw: bytes) -> str:
    if b"\x00" in raw:
        raise RbfError("NUL in text")
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError as error:
        raise RbfError("text is not utf-8") from error


def _decode_name(raw: bytes) -> str:
    return _decode_text(raw)


def _decode_bytes(raw: bytes) -> str:
    """Text when the blob is ASCII (one trailing NUL allowed), else hex."""
    if len(raw) > MAX_TEXT:
        raise RbfError("text length exceeds limit")
    body = raw[:-1] if raw.endswith(b"\x00") else raw
    if all(byte in (9, 10, 13) or 32 <= byte < 127 for byte in body):
        return body.decode("ascii")
    return "hex:" + raw.hex()


def _read_name(reader: _Reader) -> str:
    length = reader.u16()
    if length > MAX_NAME:
        raise RbfError(f"name length {length}")
    return _decode_text(reader.raw(length))


def _read_scalar(reader: _Reader, data_type: int, wide: bool) -> object:
    if data_type == TYPE_INT:
        if wide:
            lo, hi = struct.unpack_from("<II", reader.raw(8))
            if hi == 0:
                return lo
            if hi == 0xFFFFFFFF:
                return struct.unpack("<q", struct.pack("<II", lo, hi))[0]
            raise RbfError(f"int high dword {hi:#x}")
        return struct.unpack("<I", reader.raw(4))[0]
    if data_type == TYPE_FLOAT:
        if wide:
            tag, value = struct.unpack("<If", reader.raw(8))
            return ("float", tag, value)
        return ("float", 0, reader.f32())
    if data_type == TYPE_VEC3:
        count = 6 if wide else 3
        reader.need(4 * count)
        values = struct.unpack_from("<" + "f" * count, reader.data, reader.pos)
        reader.pos += 4 * count
        if wide:
            tags, coords = values[0::2], values[1::2]
            if any(tags):
                raise RbfError("tagged vec3 is not used in 1.0.2.1")
            values = coords
        return ("vec3", values)
    if data_type == TYPE_STRING:
        length = reader.u16()
        if length > MAX_TEXT:
            raise RbfError(f"string length {length}")
        return _decode_text(reader.raw(length))
    raise RbfError(f"unsupported type {data_type:#x}")


def _open_struct(reader: _Reader, name: str) -> _Node:
    x1 = reader.u16()
    x2 = reader.u16()
    pending = reader.u16()
    if x1 or x2:
        raise RbfError(f"struct flags {x1:#x},{x2:#x} on {name}")
    if pending > MAX_PENDING:
        raise RbfError(f"pending {pending}")
    node = _Node(name)
    node.pending = pending
    return node


def decode_rbf(data: bytes) -> tuple[_Node, dict]:
    """Parse one RBF0 document. The second item is structural metadata."""
    reader = _Reader(data)
    if reader.raw(4) != MAGIC:
        raise RbfError("missing RBF0 magic")
    wide = False
    layout = "classic"
    version = 0
    flags = 0
    if reader.size - reader.pos >= 2 and reader.data[reader.pos:reader.pos + 2] == V1_MARK:
        reader.raw(2)
        version = reader.u16()
        flags = reader.u16()
        if version != 1 or flags != 0:
            raise RbfError(f"unsupported v1 header version={version} flags={flags:#x}")
        wide = True
        layout = "v1"
        root = _open_struct(reader, _read_name(reader))
        descriptors: list[tuple[str, int]] = [(root.name, TYPE_STRUCT)]
    else:
        root = None
        descriptors = []

    stack: list[_Node] = []
    current = root
    opcodes: Counter[str] = Counter()

    while reader.pos < reader.size:
        if current is not None and not stack and current.pending == 0:
            tail = reader.data[reader.pos:]
            if tail and all(byte == OP_CLOSE for byte in tail):
                if len(tail) > 16:
                    raise RbfError(f"FF tail is {len(tail)} bytes")
                reader.pos = reader.size
                break
        index = reader.u8()
        if index == OP_CLOSE:
            if reader.u8() != OP_CLOSE:
                raise RbfError(f"broken close at {reader.pos}")
            opcodes["close"] += 1
            if current is None or current.pending:
                raise RbfError("close with pending attributes")
            if not stack:
                tail = reader.data[reader.pos:]
                if tail and not all(byte == OP_CLOSE for byte in tail):
                    raise RbfError(f"trailing bytes at {reader.pos}")
                if len(tail) > 16:
                    raise RbfError(f"FF tail is {len(tail)} bytes")
                reader.pos = reader.size
                break
            current = stack.pop()
            continue
        if index == OP_BYTES:
            if reader.u8() != OP_CLOSE:
                raise RbfError("broken bytes opcode")
            length = reader.i32()
            if length < 0 or length > MAX_TEXT:
                raise RbfError(f"bytes length {length}")
            text = _decode_bytes(reader.raw(length))
            if current is None:
                raise RbfError("bytes before root")
            current.add(text, None)
            opcodes["bytes"] += 1
            continue
        data_type = reader.u8()
        if index == len(descriptors):
            name = _read_name(reader)
            descriptors.append((name, data_type))
            opcodes["descriptor"] += 1
        elif index < len(descriptors):
            name = descriptors[index][0]
        else:
            raise RbfError(f"descriptor {index} of {len(descriptors)} at {reader.pos}")
        if data_type == TYPE_STRUCT:
            node = _open_struct(reader, name)
            opcodes["struct"] += 1
            if current is None:
                current = node
                root = node
            else:
                current.add(node, None)
                stack.append(current)
                current = node
            continue
        if data_type in (TYPE_BOOL_TRUE, TYPE_BOOL_FALSE):
            value: object = data_type == TYPE_BOOL_TRUE
            opcodes["bool"] += 1
        elif data_type == TYPE_INT:
            value = _read_scalar(reader, data_type, wide)
            opcodes["int"] += 1
        elif data_type == TYPE_FLOAT:
            value = _read_scalar(reader, data_type, wide)
            opcodes["float"] += 1
        elif data_type == TYPE_VEC3:
            value = _read_scalar(reader, data_type, wide)
            opcodes["vec3"] += 1
        elif data_type == TYPE_STRING:
            value = _read_scalar(reader, data_type, wide)
            opcodes["string"] += 1
        else:
            raise RbfError(f"unsupported type {data_type:#x} at {reader.pos}")
        if current is None:
            raise RbfError("value before root")
        current.add(value, name)

    if reader.pos != reader.size or stack or root is None or root.pending:
        raise RbfError(
            f"incomplete document pos={reader.pos} size={reader.size} stack={len(stack)}"
        )
    meta = {
        "layout": layout,
        "version": version,
        "flags": flags,
        "descriptors": len(descriptors),
        "opcodes": dict(opcodes),
        "wide_scalars": wide,
    }
    return root, meta


def _xml_name(name: str) -> str:
    if not name or name[0] not in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_":
        raise RbfError(f"illegal XML name {name!r}")
    for char in name:
        if char not in "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_:.-":
            raise RbfError(f"illegal XML name {name!r}")
    return name


def _element(node: _Node) -> Element:
    element = Element(_xml_name(node.name))
    for key, value in node.attrs:
        element.set(_xml_name(key), value)
    chunks = list(node.text_parts)
    for name, item in node.kids:
        if chunks and len(element) == 0 and element.text is None:
            element.text = "".join(chunks)
            chunks.clear()
        if isinstance(item, _Node):
            element.append(_element(item))
            continue
        child = SubElement(element, _xml_name(name))
        child.text = _as_text(item)
    if chunks:
        if len(element) == 0:
            element.text = (element.text or "") + "".join(chunks)
        else:
            last = element[-1]
            last.tail = (last.tail or "") + "".join(chunks)
    return element


def to_xml(node: _Node) -> str:
    element = _element(node)
    indent(element, space="  ")
    body = tostring(element, encoding="unicode")
    return '<?xml version="1.0" encoding="utf-8"?>\n' + body + "\n"


def _walk_schema(node: _Node, tags: dict[str, dict], roots: Counter) -> None:
    info = tags.setdefault(node.name, {"count": 0, "attributes": set(), "child_tags": set(), "text": 0})
    info["count"] += 1
    info["attributes"].update(key for key, _value in node.attrs)
    if node.text_parts:
        info["text"] += 1
    for name, item in node.kids:
        if isinstance(item, _Node):
            info["child_tags"].add(name)
            _walk_schema(item, tags, roots)
        else:
            info["child_tags"].add(name)
            leaf = tags.setdefault(name, {"count": 0, "attributes": set(), "child_tags": set(), "text": 0})
            leaf["count"] += 1
            leaf["text"] += 1


def schema_from_tree(node: _Node, meta: dict) -> dict:
    tags: dict[str, dict] = {}
    _walk_schema(node, tags, Counter())
    return {
        "layout": meta["layout"],
        "root": node.name,
        "descriptors": meta["descriptors"],
        "opcodes": meta["opcodes"],
        "tags": {
            name: {
                "count": info["count"],
                "attributes": sorted(info["attributes"]),
                "child_tags": sorted(info["child_tags"]),
                "text_nodes": info["text"],
            }
            for name, info in sorted(tags.items())
        },
    }


def decode_file(path: Path) -> str:
    data = path.read_bytes()
    node, _meta = decode_rbf(data)
    return to_xml(node)


def _load_entries(rpf: Path) -> list[tuple[int, bytes]]:
    """Reuse the RPF9 block walker so multi-block zlib blobs match the scan."""
    try:
        from tools.rpf9_meta_inspect import _reassemble, scan_path
    except ImportError:
        from rpf9_meta_inspect import _reassemble, scan_path

    scanned = scan_path(rpf)
    found: list[tuple[int, bytes]] = []
    size = rpf.stat().st_size
    with rpf.open("rb") as handle:
        for entry in scanned["entries"]:
            if entry.get("kind") != "rbf0":
                continue
            recovered = _reassemble(handle, size, entry["offset"])
            if recovered is None:
                continue
            payload, _end = recovered
            found.append((entry["offset"], payload))
    return found


def scan_rpf(rpf: Path, out_schema_json: Path) -> dict:
    decoded = 0
    failed: list[dict] = []
    layouts: Counter[str] = Counter()
    roots: Counter[str] = Counter()
    opcodes: Counter[str] = Counter()
    tags: dict[str, dict] = {}
    for offset, payload in _load_entries(rpf):
        try:
            node, meta = decode_rbf(payload)
        except (RbfError, OSError, struct.error) as error:
            failed.append({"offset": offset, "bytes": len(payload), "error": type(error).__name__})
            continue
        decoded += 1
        layouts[meta["layout"]] += 1
        roots[node.name] += 1
        opcodes.update(meta["opcodes"])
        _walk_schema(node, tags, roots)
    total = decoded + len(failed)
    summary = {
        "source": str(rpf),
        "rbf0_count": total,
        "decoded": decoded,
        "failed": len(failed),
        "decode_rate": (decoded / total) if total else 0.0,
        "layouts": dict(layouts),
        "roots": dict(roots.most_common()),
        "opcodes": dict(opcodes),
        "failures": failed,
        "tags": {
            name: {
                "count": info["count"],
                "attributes": sorted(info["attributes"]),
                "child_tags": sorted(info["child_tags"]),
                "text_nodes": info["text"],
            }
            for name, info in sorted(tags.items())
        },
    }
    out_schema_json.parent.mkdir(parents=True, exist_ok=True)
    out_schema_json.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    return summary


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Decode RBF0 binary XML")
    sub = parser.add_subparsers(dest="command", required=True)
    decode = sub.add_parser("decode", help="decode one RBF0 file to XML on stdout")
    decode.add_argument("file", type=Path)
    scan = sub.add_parser("scan-rpf", help="decode every RBF0 blob in an RPF9 archive")
    scan.add_argument("rpf", type=Path)
    scan.add_argument("--out-schema-json", type=Path, required=True)
    args = parser.parse_args(argv)
    if args.command == "decode":
        sys.stdout.write(decode_file(args.file))
        return 0
    summary = scan_rpf(args.rpf, args.out_schema_json)
    print(
        f"{summary['decoded']}/{summary['rbf0_count']} rbf0 "
        f"({summary['decode_rate']:.4f}) -> {args.out_schema_json}"
    )
    return 0 if summary["failed"] == 0 else 1


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except RbfError as error:
        print(f"rbf0: {error}", file=sys.stderr)
        raise SystemExit(2) from error
