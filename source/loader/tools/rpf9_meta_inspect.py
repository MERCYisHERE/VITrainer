"""RPF9 plain-text XML, RBF0, and PSIN metadata inspector.

Scans 4096-byte pages for zlib streams (and uncompressed page headers),
reassembles 64 KiB blocks the way Rpf9PsinRecovery does, and checks the
PSIN CHKS Jenkins fold from PsinMetadata (seed 0x3FAC7125).
"""

from __future__ import annotations

import argparse
import io
import json
import re
import sys
import zlib
import xml.etree.ElementTree as ET
from collections import Counter
from pathlib import Path
from typing import BinaryIO


PAGE = 4096
BLOCK_BYTES = 65536
MAX_BYTES = 16 * 1024 * 1024
SCAN_BLOCK = 4 * 1024 * 1024
CHKS_SEED = 0x3FAC7125
TAGS = ("PSIN", "LSCH", "LENM", "LSNS", "LGID", "LRSC", "CHKS")
MAP_TAGS = ("PSIN", "PMAP", "PSCH", "PSIG", "STDN", "STNS", "CHKS")
_WS = b" \t\r\n"


def zlib_header(data: bytes) -> bool:
    if len(data) < 2:
        return False
    cmf, flg = data[0], data[1]
    if (cmf & 15) != 8 or (cmf >> 4) > 7:
        return False
    if ((cmf << 8) + flg) % 31 != 0:
        return False
    return (flg & 32) == 0


def _be_u32(data: bytes, offset: int) -> int:
    return int.from_bytes(data[offset:offset + 4], "big")


def _le_u16(data: bytes, offset: int) -> int:
    return int.from_bytes(data[offset:offset + 2], "little")


def tags_of(data: bytes) -> tuple[str, ...]:
    if len(data) < 8:
        return TAGS
    second = min(_be_u32(data, 4), 2**31 - 1)
    if 8 <= second <= len(data) - 4 and data[second:second + 4] == b"PMAP":
        return MAP_TAGS
    return TAGS


def required_length(data: bytes) -> int:
    """Return full PSIN size, 0 when the chain is invalid, or -1 when truncated."""
    position = 0
    for expected in tags_of(data):
        if position > len(data) - 8:
            return -1
        tag = data[position:position + 4]
        if tag != expected.encode("ascii"):
            return 0
        length = _be_u32(data, position + 4)
        position += length
        if length < 8 or position > MAX_BYTES:
            return 0
    return position


def jenkins_checksum(data: bytes, trailer: int) -> int:
    """CHKS fold. Bytes [trailer+8, trailer+16) are treated as zero."""
    hash_value = CHKS_SEED
    start, end = trailer + 8, trailer + 16
    for index, byte in enumerate(data):
        if start <= index < end:
            folded = 0
        else:
            folded = byte if byte < 128 else byte - 256
        hash_value = (hash_value + (folded & 0xFFFFFFFF)) & 0xFFFFFFFF
        hash_value = (hash_value + ((hash_value << 10) & 0xFFFFFFFF)) & 0xFFFFFFFF
        hash_value ^= hash_value >> 6
    hash_value = (hash_value + ((hash_value << 3) & 0xFFFFFFFF)) & 0xFFFFFFFF
    hash_value ^= hash_value >> 11
    hash_value = (hash_value + ((hash_value << 15) & 0xFFFFFFFF)) & 0xFFFFFFFF
    return hash_value


def inspect_psin(data: bytes) -> dict | None:
    if len(data) < 68 or len(data) > MAX_BYTES or not data.startswith(b"PSIN"):
        return None
    tags = tags_of(data)
    sections = []
    position = 0
    for index, expected in enumerate(tags):
        if position > len(data) - 8:
            return None
        if data[position:position + 4] != expected.encode("ascii"):
            return None
        length = _be_u32(data, position + 4)
        if length < 8 or length > len(data) - position:
            return None
        if index == len(tags) - 1 and length != 20:
            return None
        sections.append({"tag": expected, "offset": position, "length": length})
        position += length
    if position != len(data):
        return None
    trailer = sections[-1]["offset"]
    if _be_u32(data, trailer + 8) != len(data):
        return None
    stored = _be_u32(data, trailer + 12)
    digest = jenkins_checksum(data, trailer)
    platform = _be_u32(data, trailer + 16)
    return {
        "length": len(data),
        "sections": sections,
        "stored_checksum": stored,
        "checksum": digest,
        "platform_tag": platform,
        "verified": digest == stored,
        "strings": _ascii_strings(data),
        "counts": _psin_counts(data, sections),
    }


def _ascii_strings(data: bytes, minimum: int = 4, limit: int = 80) -> list[str]:
    found: list[str] = []
    token = bytearray()
    for byte in data:
        if 32 <= byte < 127:
            token.append(byte)
            continue
        if len(token) >= minimum:
            found.append(token.decode("ascii")[:180])
            if len(found) >= limit:
                return found
        token.clear()
    if len(token) >= minimum and len(found) < limit:
        found.append(token.decode("ascii")[:180])
    return found


def _plausible_count(value: int, section_length: int, stride: int) -> bool:
    if value < 0 or value > 100_000:
        return False
    return 12 + value * stride <= section_length + 64


def _psin_counts(data: bytes, sections: list[dict]) -> dict:
    by_tag = {section["tag"]: section for section in sections}
    counts: dict[str, int] = {}
    lrsc = by_tag.get("LRSC")
    if lrsc and lrsc["length"] >= 8 + 0x3E:
        payload = lrsc["offset"] + 8
        # Descriptor image copied into LRSC: +0x48/+0x4A/+0x4C land at payload+0x38.
        struct_count = _le_u16(data, payload + 0x38)
        lenm_count = _le_u16(data, payload + 0x3A)
        schema_count = _le_u16(data, payload + 0x3C)
        if _plausible_count(struct_count, by_tag.get("LSCH", lrsc)["length"], 0x20):
            counts["structure_count"] = struct_count
        if _plausible_count(lenm_count, by_tag.get("LENM", lrsc)["length"], 0x18):
            counts["enum_count"] = lenm_count
        if _plausible_count(schema_count, by_tag.get("PSIN", lrsc)["length"], 0x10):
            counts["schema_table_count"] = schema_count
    psch = by_tag.get("PSCH") or by_tag.get("LSCH")
    if psch and psch["length"] >= 12:
        defined = _be_u32(data, psch["offset"] + 8)
        if _plausible_count(defined, psch["length"], 8):
            counts["definition_count"] = defined
    return counts


def _classify(prefix: bytes) -> str | None:
    data = prefix
    if data.startswith(b"\xef\xbb\xbf"):
        data = data[3:]
    index = 0
    while index < len(data) and data[index] in _WS:
        index += 1
    data = data[index:]
    if data.startswith(b"<?xml"):
        return "xml"
    if len(data) >= 2 and data[0] == ord("<") and (65 <= data[1] <= 90 or 97 <= data[1] <= 122):
        return "xml"
    if data.startswith(b"PSIN"):
        return "psin"
    if data.startswith(b"RBF0"):
        return "rbf0"
    return None


def _parse_xml(data: bytes) -> ET.Element | None:
    payload = data
    if payload.startswith(b"\xef\xbb\xbf"):
        payload = payload[3:]
    index = 0
    while index < len(payload) and payload[index] in _WS:
        index += 1
    payload = payload[index:]
    if _classify(payload) != "xml":
        return None
    try:
        return ET.fromstring(payload)
    except ET.ParseError as error:
        message = str(error)
        # Incomplete documents must wait for the next 64 KiB block.
        if any(token in message for token in ("unclosed", "no element found", "mismatched")):
            return None
        match = re.search(r"line (\d+), column (\d+)", message)
        if not match:
            return None
        line, column = int(match.group(1)), int(match.group(2))
        lines = payload.splitlines(keepends=True)
        if line < 1 or line > len(lines):
            return None
        offset = sum(len(lines[i]) for i in range(line - 1)) + (column - 1)
        for end in (offset, offset + 1):
            if end <= 0 or end > len(payload):
                continue
            try:
                return ET.fromstring(payload[:end])
            except ET.ParseError:
                continue
        return None


def _xml_stats(root: ET.Element) -> dict:
    nodes: dict[str, dict] = {}

    def walk(element: ET.Element, depth: int) -> None:
        node = nodes.setdefault(element.tag, {"count": 0, "attributes": set(), "child_tags": set()})
        node["count"] += 1
        node["attributes"].update(element.attrib)
        for child in list(element):
            node["child_tags"].add(child.tag)
            if depth < 6:
                walk(child, depth + 1)

    walk(root, 0)
    return {
        "root": root.tag,
        "element_count": sum(node["count"] for node in nodes.values()),
        "tags": {
            tag: {
                "count": node["count"],
                "attributes": sorted(node["attributes"]),
                "child_tags": sorted(node["child_tags"]),
            }
            for tag, node in sorted(nodes.items())
        },
    }


def _read(stream: BinaryIO, offset: int, count: int) -> bytes:
    stream.seek(offset)
    return stream.read(count)


def _try_inflate(stream: BinaryIO, size: int, offset: int, maximum: int) -> tuple[bytes, int] | None:
    if maximum < 1 or offset < 0 or offset > size - 6:
        return None
    if not zlib_header(_read(stream, offset, 2)):
        return None
    stream.seek(offset)
    decoder = zlib.decompressobj()
    output = bytearray()
    remaining = min(size - offset, maximum + 1024 * 1024)
    consumed = 0
    while consumed < remaining:
        chunk = stream.read(min(65536, remaining - consumed))
        if not chunk:
            break
        consumed += len(chunk)
        try:
            part = decoder.decompress(chunk)
        except zlib.error:
            return None
        if part:
            if len(output) + len(part) > maximum:
                return None
            output.extend(part)
        if decoder.eof:
            packed = consumed - len(decoder.unused_data)
            if len(output) < 8 or packed < 6:
                return None
            return bytes(output), packed
    return None


def _zero_padding(stream: BinaryIO, size: int, start: int, end: int) -> bool:
    if start < 0 or end < start or end - start > 15 or end > size - 6:
        return False
    return _read(stream, start, end - start) == b"\x00" * (end - start)


def _reassemble(stream: BinaryIO, size: int, offset: int) -> tuple[bytes, int] | None:
    inflated = _try_inflate(stream, size, offset, MAX_BYTES)
    if inflated is None:
        return None
    block, packed = inflated
    parts: list[tuple[bytes, bool]] = [(block, False)]
    cursor = offset + packed
    file_end = cursor

    def finish(blob: bytes, kind: str, end: int) -> tuple[bytes, int] | None:
        if kind == "psin":
            required = required_length(blob)
            if required <= 0 or len(blob) < required:
                return None
            if len(blob) == required:
                return blob, end
            # Only a raw tail may be trimmed back to RequiredLength.
            if parts[-1][1] and len(blob) - len(parts[-1][0]) < required:
                extra = len(blob) - required
                return blob[:required], end - extra
            return None
        if kind == "xml" and _parse_xml(blob) is not None:
            return blob, end
        if kind == "rbf0" and blob.startswith(b"RBF0"):
            return blob, end
        return None

    while True:
        blob = b"".join(part for part, _raw in parts)
        kind = _classify(blob[:64])
        if kind == "psin":
            required = required_length(blob)
            if required == 0:
                return None
            if required > 0 and len(blob) >= required:
                return finish(blob, kind, file_end)
        elif kind == "xml" and _parse_xml(blob) is not None:
            return blob, file_end
        elif kind == "rbf0" and len(parts[-1][0]) != BLOCK_BYTES:
            return blob, file_end
        elif kind is None:
            return None
        if len(parts[-1][0]) != BLOCK_BYTES or len(blob) > MAX_BYTES - BLOCK_BYTES:
            break
        nxt = (cursor + 15) & ~15
        if _zero_padding(stream, size, cursor, nxt):
            follow = _try_inflate(stream, size, nxt, MAX_BYTES - len(blob))
            if follow is not None:
                part, part_packed = follow
                parts.append((part, False))
                cursor = nxt + part_packed
                file_end = cursor
                continue
        if nxt >= size:
            break
        raw_len = min(BLOCK_BYTES, size - nxt)
        raw = _read(stream, nxt, raw_len)
        if len(raw) < 6:
            break
        parts.append((raw, True))
        cursor = nxt + len(raw)
        file_end = cursor
    return finish(b"".join(part for part, _raw in parts), _classify(b"".join(part for part, _raw in parts)[:64]) or "", file_end)


def _raw_document(stream: BinaryIO, size: int, offset: int, kind: str) -> tuple[bytes, int] | None:
    if kind == "psin":
        window = _read(stream, offset, min(MAX_BYTES, size - offset))
        required = required_length(window)
        if required <= 0 or required > len(window):
            return None
        return window[:required], offset + required
    if kind == "rbf0":
        chunk = _read(stream, offset, min(BLOCK_BYTES, size - offset))
        if len(chunk) < 8 or not chunk.startswith(b"RBF0"):
            return None
        return chunk, offset + len(chunk)
    data = bytearray()
    cursor = offset
    while cursor < size and len(data) < MAX_BYTES:
        piece = _read(stream, cursor, min(BLOCK_BYTES, size - cursor))
        if not piece:
            break
        data.extend(piece)
        cursor += len(piece)
        if _parse_xml(data) is not None:
            return bytes(data), cursor
    return None


def _entry_from_payload(kind: str, offset: int, payload: bytes, encoding: str) -> dict | None:
    if kind == "xml":
        root = _parse_xml(payload)
        if root is None:
            return None
        stats = _xml_stats(root)
        return {
            "kind": "xml",
            "offset": offset,
            "encoding": encoding,
            "bytes": len(payload),
            "root": stats["root"],
            "element_count": stats["element_count"],
            "tags": stats["tags"],
            "_payload": payload,
        }
    if kind == "psin":
        inspected = inspect_psin(payload)
        if inspected is None or not inspected["verified"]:
            return None
        inspected.pop("checksum")
        return {
            "kind": "psin",
            "offset": offset,
            "encoding": encoding,
            "bytes": inspected["length"],
            "platform_tag": inspected["platform_tag"],
            "stored_checksum": f"0x{inspected['stored_checksum']:08X}",
            "sections": inspected["sections"],
            "counts": inspected["counts"],
            "strings": inspected["strings"],
        }
    if kind == "rbf0" and payload.startswith(b"RBF0"):
        return {
            "kind": "rbf0",
            "offset": offset,
            "encoding": encoding,
            "bytes": len(payload),
        }
    return None


def _probe_prefix(comp: bytes) -> str | None:
    if not zlib_header(comp):
        return None
    decoder = zlib.decompressobj()
    output = bytearray()
    try:
        output.extend(decoder.decompress(comp))
    except zlib.error:
        pass
    if not output:
        return None
    return _classify(bytes(output[:64]))


def scan_stream(stream: BinaryIO, size: int, label: str) -> dict:
    candidates: list[tuple[int, str, str]] = []
    position = 0
    while position < size:
        count = min(SCAN_BLOCK, size - position)
        buffer = _read(stream, position, count + (0 if position + count >= size else PAGE))
        limit = count if position + count >= size else count
        # Keep a full 4096-byte probe window when the next scan block continues the file.
        if position + count < size:
            limit = count
        page = 0
        window_end = min(len(buffer), count if position + count >= size else count + PAGE)
        while page + 6 < window_end and page < count:
            absolute = position + page
            head = buffer[page:page + 64]
            raw_kind = _classify(head)
            if raw_kind is not None:
                candidates.append((absolute, raw_kind, "raw"))
            if zlib_header(buffer[page:page + 2]):
                window = buffer[page:page + min(len(buffer) - page, PAGE)]
                kind = _probe_prefix(window)
                if kind is not None:
                    candidates.append((absolute, kind, "zlib"))
            page += PAGE
        position += count
        if size > SCAN_BLOCK and position % (SCAN_BLOCK * 16) == 0:
            print(f"scan {label}: {position}/{size}", file=sys.stderr)

    entries = []
    covered_until = 0
    seen = set()
    for offset, kind, encoding in candidates:
        if offset < covered_until or (offset, encoding) in seen:
            continue
        seen.add((offset, encoding))
        if encoding == "zlib":
            recovered = _reassemble(stream, size, offset)
        else:
            recovered = _raw_document(stream, size, offset, kind)
        if recovered is None:
            continue
        payload, end = recovered
        actual = _classify(payload[:64]) or kind
        entry = _entry_from_payload(actual, offset, payload, encoding)
        if entry is None:
            continue
        entries.append(entry)
        covered_until = max(covered_until, end)

    counts = Counter(entry["kind"] for entry in entries)
    roots = Counter(entry["root"] for entry in entries if entry["kind"] == "xml")
    public = []
    for entry in entries:
        item = dict(entry)
        item.pop("_payload", None)
        public.append(item)
    return {
        "source": label,
        "size": size,
        "xml_count": counts.get("xml", 0),
        "psin_count": counts.get("psin", 0),
        "rbf0_count": counts.get("rbf0", 0),
        "root_tags": dict(roots.most_common()),
        "entries": public,
        "_payloads": {entry["offset"]: entry["_payload"] for entry in entries if "_payload" in entry},
    }


def scan_path(path: Path) -> dict:
    with path.open("rb") as handle:
        return scan_stream(handle, path.stat().st_size, str(path))


def scan_bytes(data: bytes, label: str = "memory") -> dict:
    return scan_stream(io.BytesIO(data), len(data), label)


def _safe_name(text: str) -> str:
    cleaned = "".join(char if char.isalnum() or char in "._-" else "_" for char in text)
    cleaned = cleaned.strip("._") or "item"
    return cleaned[:80]


def _dump_scan(result: dict, xml_dir: Path | None, psin_dir: Path | None) -> None:
    payloads: dict[int, bytes] = result.get("_payloads", {})
    for entry in result["entries"]:
        if entry["kind"] == "xml" and xml_dir is not None:
            xml_dir.mkdir(parents=True, exist_ok=True)
            payload = payloads.get(entry["offset"])
            if payload is None:
                continue
            name = f"{entry['offset']:016X}_{_safe_name(entry['root'])}.xml"
            target = xml_dir / name
            target.write_bytes(payload)
            entry["dump"] = str(target)
        if entry["kind"] == "psin" and psin_dir is not None:
            psin_dir.mkdir(parents=True, exist_ok=True)
            name = f"{entry['offset']:016X}_psin.json"
            target = psin_dir / name
            summary = {key: value for key, value in entry.items() if key != "dump"}
            target.write_text(json.dumps(summary, indent=2), encoding="utf-8")
            entry["dump"] = str(target)


def _value_kind(text: str) -> str:
    stripped = text.strip()
    if stripped == "":
        return "empty"
    if stripped.lower() in {"true", "false"}:
        return "bool"
    try:
        int(stripped, 10)
        return "int"
    except ValueError:
        pass
    try:
        float(stripped)
        return "float"
    except ValueError:
        return "string"


def _observe(bucket: dict, text: str) -> None:
    kind = _value_kind(text)
    bucket["types"].add(kind)
    bucket["count"] += 1
    if kind == "int":
        value = int(text.strip(), 10)
        bucket["min"] = value if bucket["min"] is None else min(bucket["min"], value)
        bucket["max"] = value if bucket["max"] is None else max(bucket["max"], value)
    elif kind == "float":
        value = float(text.strip())
        bucket["min"] = value if bucket["min"] is None else min(bucket["min"], value)
        bucket["max"] = value if bucket["max"] is None else max(bucket["max"], value)
    if kind in {"string", "bool"} and len(text) <= 64:
        bucket["values"].add(text)


def _new_bucket() -> dict:
    return {"types": set(), "count": 0, "min": None, "max": None, "values": set()}


def _finish_bucket(bucket: dict) -> dict:
    kinds = sorted(bucket["types"])
    result: dict = {"types": kinds, "count": bucket["count"]}
    if bucket["min"] is not None and kinds and set(kinds) <= {"int", "float"}:
        result["min"] = bucket["min"]
        result["max"] = bucket["max"]
    values = bucket["values"]
    if values and len(values) <= 24 and set(kinds) <= {"string", "bool", "empty"}:
        result["values"] = sorted(values)
    elif values:
        result["unique_count"] = len(values)
    return result


def summarize_xml_file(path: Path) -> dict | None:
    try:
        root = ET.parse(path).getroot()
    except (ET.ParseError, OSError):
        return None
    tree: dict[str, dict] = {}

    def walk(element: ET.Element) -> None:
        node = tree.setdefault(element.tag, {"count": 0, "attributes": {}, "text": _new_bucket(), "children": Counter()})
        node["count"] += 1
        for name, value in element.attrib.items():
            _observe(node["attributes"].setdefault(name, _new_bucket()), value)
        if element.text and element.text.strip():
            _observe(node["text"], element.text.strip())
        for child in list(element):
            node["children"][child.tag] += 1
            walk(child)

    walk(root)

    def pack(tag: str) -> dict:
        node = tree[tag]
        text = _finish_bucket(node["text"])
        return {
            "tag": tag,
            "count": node["count"],
            "attributes": {name: _finish_bucket(bucket) for name, bucket in sorted(node["attributes"].items())},
            "text": text if text["count"] else {"types": [], "count": 0},
            "children": [
                {"tag": child, "count": count} for child, count in sorted(node["children"].items())
            ],
        }

    return {"file": path.name, "root": root.tag, "nodes": [pack(tag) for tag in sorted(tree)]}


def schema_summary(xml_dir: Path) -> dict:
    files = sorted(path for path in xml_dir.rglob("*") if path.is_file() and path.suffix.lower() in {".xml", ".meta"})
    schemas = []
    roots: Counter[str] = Counter()
    for path in files:
        summary = summarize_xml_file(path)
        if summary is None:
            continue
        schemas.append(summary)
        roots[summary["root"]] += 1
    return {"xml_dir": str(xml_dir), "file_count": len(schemas), "root_tags": dict(roots.most_common()), "schemas": schemas}


def _scan_loose_xml(path: Path) -> dict:
    entries = []
    for file_path in sorted(path.rglob("*")):
        if not file_path.is_file():
            continue
        if file_path.suffix.lower() not in {".xml", ".meta"}:
            continue
        payload = file_path.read_bytes()
        entry = _entry_from_payload("xml", 0, payload, "file")
        if entry is None:
            continue
        entry["path"] = str(file_path)
        entries.append(entry)
    counts = Counter(entry["kind"] for entry in entries)
    roots = Counter(entry["root"] for entry in entries)
    public = []
    payloads = {}
    for index, entry in enumerate(entries):
        payloads[index] = entry.pop("_payload", b"")
        entry["offset"] = index
        public.append(entry)
    return {
        "source": str(path),
        "size": 0,
        "xml_count": counts.get("xml", 0),
        "psin_count": 0,
        "rbf0_count": 0,
        "root_tags": dict(roots.most_common()),
        "entries": public,
        "_payloads": payloads,
    }


def _write_json(path: Path, payload: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload, indent=2), encoding="utf-8")


def _public_result(result: dict) -> dict:
    return {key: value for key, value in result.items() if not key.startswith("_")}


def command_scan(args: argparse.Namespace) -> int:
    target = Path(args.target)
    xml_dir = Path(args.dump_xml) if args.dump_xml else None
    psin_dir = Path(args.dump_psin) if args.dump_psin else None
    if target.is_dir():
        loose = _scan_loose_xml(target)
        _dump_scan(loose, xml_dir, psin_dir)
        archives = []
        for file_path in sorted(target.rglob("*")):
            if file_path.is_file() and file_path.suffix.lower() == ".rpf":
                archives.append(scan_path(file_path))
        merged_entries = list(loose["entries"])
        roots: Counter[str] = Counter(loose["root_tags"])
        xml_count = loose["xml_count"]
        psin_count = 0
        rbf0_count = 0
        for result in archives:
            _dump_scan(result, xml_dir, psin_dir)
            merged_entries.extend(result["entries"])
            roots.update(result["root_tags"])
            xml_count += result["xml_count"]
            psin_count += result["psin_count"]
            rbf0_count += result["rbf0_count"]
        body = {
            "source": str(target),
            "xml_count": xml_count,
            "psin_count": psin_count,
            "rbf0_count": rbf0_count,
            "root_tags": dict(roots.most_common()),
            "entries": merged_entries,
        }
    else:
        result = scan_path(target)
        _dump_scan(result, xml_dir, psin_dir)
        body = _public_result(result)
    _write_json(Path(args.out_json), body)
    print(
        f"{body['xml_count']} xml, {body['psin_count']} psin, {body['rbf0_count']} rbf0 -> {args.out_json}"
    )
    return 0


def command_schema(args: argparse.Namespace) -> int:
    summary = schema_summary(Path(args.xml_dir))
    _write_json(Path(args.out_json), summary)
    print(f"{summary['file_count']} schemas -> {args.out_json}")
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description="Inspect RPF9 pages for XML, RBF0, and PSIN metadata")
    sub = parser.add_subparsers(dest="command", required=True)
    scan = sub.add_parser("scan", help="scan an RPF file or a directory")
    scan.add_argument("target")
    scan.add_argument("--out-json", required=True)
    scan.add_argument("--dump-xml")
    scan.add_argument("--dump-psin")
    scan.set_defaults(func=command_scan)
    schema = sub.add_parser("schema-summary", help="summarize extracted XML files")
    schema.add_argument("xml_dir")
    schema.add_argument("--out-json", required=True)
    schema.set_defaults(func=command_schema)
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
