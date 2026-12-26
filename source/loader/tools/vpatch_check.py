#!/usr/bin/env python3
"""Validate, conflict-check, and preview vise.xml_patch.v1 patches.

Stdlib only. Field names, op rules, virtual-path checks, and load order follow
plugins/vise-vfs/src/xml_patch_engine.hpp (schema vise.xml_patch.v1).

  python tools/vpatch_check.py validate <path-or-dir>...
  python tools/vpatch_check.py conflicts [--fail-on-conflict] <dir>...
  python tools/vpatch_check.py preview --base <xml> [--out <diff>] <path-or-dir>...

validate exits 1 on a schema, path, op, mask, bound, or XML-fragment error.
conflicts prints multi-mod destructive overlaps and exits 1 when
--fail-on-conflict is set (or when a patch file itself is invalid).
preview applies patches whose target file name matches --base, in load order
(priority, mod, source path), and prints a unified diff.
"""

from __future__ import annotations

import argparse
import difflib
import json
import math
import os
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Optional


SCHEMA_ID = "vise.xml_patch.v1"
MAX_DOCUMENT_BYTES = 16 * 1024 * 1024
MAX_OPS = 4096
MAX_XML_DEPTH = 128
MAX_JSON_DEPTH = 64
MAX_XML_NODES = 262144
MAX_ATTRS = 256
INT_MIN = -2147483648
INT_MAX = 2147483647

OPS = (
    "set_attr",
    "scale_attr",
    "add_attr",
    "set_text",
    "bitset_set",
    "bitset_clear",
    "append_child",
    "remove_node",
    "upsert_item",
)

KIND_ELEMENT = "element"
KIND_TEXT = "text"
KIND_COMMENT = "comment"
KIND_CDATA = "cdata"
KIND_PI = "pi"
KIND_MISC = "misc"

_WS = " \t\r\n"


def _configure_stdio() -> None:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is None:
            continue
        try:
            reconfigure(encoding="utf-8", errors="replace")
        except (OSError, ValueError):
            pass


def _ascii_lower_char(ch: str) -> str:
    if "A" <= ch <= "Z":
        return chr(ord(ch) + (ord("a") - ord("A")))
    return ch


def _ascii_lower(text: str) -> str:
    return "".join(_ascii_lower_char(ch) for ch in text)


def trim_ws(text: str) -> str:
    start = 0
    end = len(text)
    while start < end and text[start] in _WS:
        start += 1
    while end > start and text[end - 1] in _WS:
        end -= 1
    return text[start:end]


def _hex_value(ch: str) -> int:
    if "0" <= ch <= "9":
        return ord(ch) - ord("0")
    if "a" <= ch <= "f":
        return ord(ch) - ord("a") + 10
    if "A" <= ch <= "F":
        return ord(ch) - ord("A") + 10
    return -1


def parse_u64(text: str, base: int) -> Optional[int]:
    if not text or base not in (10, 16):
        return None
    value = 0
    limit = (1 << 64) - 1
    for ch in text:
        digit = _hex_value(ch)
        if digit < 0 or digit >= base:
            return None
        if value > (limit - digit) // base:
            return None
        value = value * base + digit
    return value


def parse_mask(text: str) -> Optional[int]:
    trimmed = trim_ws(text)
    if not trimmed:
        return None
    if len(trimmed) >= 2 and trimmed[0] == "0" and trimmed[1] in "xX":
        return parse_u64(trimmed[2:], 16)
    return parse_u64(trimmed, 10)


def _mount_char(ch: str) -> bool:
    return (
        ("a" <= ch <= "z")
        or ("A" <= ch <= "Z")
        or ("0" <= ch <= "9")
        or ch in "_.-"
    )


def normalize_vfs_path(raw: str) -> Optional[str]:
    """Canonical '<mount>:/<subpath>' key, or None when the path is illegal.

    Same rules as vise_vfs::normalize_vfs_path: ASCII-lower, slash fold,
    drop '.' segments, reject '..', controls, a bad mount, and an empty tail.
    """
    if not isinstance(raw, str) or not raw:
        return None
    try:
        size = len(raw.encode("utf-8"))
    except UnicodeEncodeError:
        return None
    if size > 1024:
        return None
    colon = raw.find(":")
    if colon <= 0 or colon > 64:
        return None
    mount = raw[:colon]
    if mount in (".", ".."):
        return None
    for ch in mount:
        if not _mount_char(ch):
            return None
    rest = raw[colon + 1 :]
    while rest and rest[0] in "/\\":
        rest = rest[1:]
    if not rest:
        return None
    parts: list[str] = []
    index = 0
    length = len(rest)
    while index < length:
        while index < length and rest[index] in "/\\":
            index += 1
        if index >= length:
            break
        start = index
        while index < length and rest[index] not in "/\\":
            code = ord(rest[index])
            if code < 0x20 or code == 0x7F or rest[index] == ":":
                return None
            index += 1
        segment = rest[start:index]
        if segment == ".":
            continue
        if segment == "..":
            return None
        parts.append(_ascii_lower(segment))
    if not parts:
        return None
    return _ascii_lower(mount) + ":/" + "/".join(parts)


def target_filename(target: str) -> str:
    slash = target.rfind("/")
    name = target[slash + 1 :] if slash >= 0 else target
    return _ascii_lower(name)


@dataclass
class PatchOp:
    op: str
    path: str
    attr: str = ""
    has_attr: bool = False
    value: str = ""
    has_value: bool = False
    xml: str = ""
    has_xml: bool = False
    mask: str = ""
    has_mask: bool = False
    dedupe_text: str = ""
    has_dedupe_text: bool = False
    dedupe_child: str = ""
    dedupe_value: str = ""
    match_child: str = ""
    match_value: str = ""
    factor: float = 1.0
    has_factor: bool = False
    delta: float = 0.0
    has_delta: bool = False
    min_value: float = 0.0
    has_min: bool = False
    max_value: float = 0.0
    has_max: bool = False


@dataclass
class PatchDocument:
    schema: str
    mod: str
    priority: int
    target: str
    source_path: str
    ops: list[PatchOp]
    display_path: str = ""


@dataclass
class Conflict:
    target: str
    path: str
    field: str
    mod_a: str
    mod_b: str
    detail: str

    def format_line(self) -> str:
        return (
            f"conflict: {self.mod_a} vs {self.mod_b} field {self.field} "
            f"path {self.path} ({self.detail})"
        )


def sort_patches(patches: list[PatchDocument]) -> list[PatchDocument]:
    """vise-vfs load order: priority, then mod, then source path. Low first."""
    return sorted(patches, key=lambda doc: (doc.priority, doc.mod, doc.source_path))


def _json_error(message: str) -> str:
    if message.startswith("JSON:"):
        return message
    return "JSON: " + message


def _walk_containers(value: object, depth: int) -> None:
    if isinstance(value, dict):
        if depth >= MAX_JSON_DEPTH:
            raise ValueError("nesting exceeds limit")
        for child in value.values():
            _walk_containers(child, depth + 1)
        return
    if isinstance(value, list):
        if depth >= MAX_JSON_DEPTH:
            raise ValueError("nesting exceeds limit")
        for child in value:
            _walk_containers(child, depth + 1)
        return
    if isinstance(value, float) and not math.isfinite(value):
        raise ValueError("non-finite number")


def parse_json_text(text: str) -> tuple[Optional[object], Optional[str]]:
    def reject_constant(name: str) -> None:
        raise ValueError(f"non-finite number {name}")

    try:
        value = json.loads(text, parse_constant=reject_constant)
        _walk_containers(value, 0)
    except ValueError as exc:
        return None, _json_error(str(exc))
    return value, None


def _is_json_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool)


def _require_string(obj: dict, key: str, required: bool) -> tuple[Optional[str], Optional[str]]:
    if key not in obj:
        if required:
            return None, f"JSON: missing string '{key}'"
        return None, None
    value = obj[key]
    if not isinstance(value, str):
        return None, f"JSON: field '{key}' must be a string"
    return value, None


def _take_number(obj: dict, key: str) -> tuple[Optional[float], bool, Optional[str]]:
    if key not in obj:
        return None, False, None
    value = obj[key]
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None, False, f"JSON: field '{key}' must be a finite number"
    number = float(value)
    if not math.isfinite(number):
        return None, False, f"JSON: field '{key}' must be a finite number"
    return number, True, None


@dataclass
class Seg:
    tag: str
    pred: str = "none"  # none, child, attr, text, index
    key: str = ""
    value: str = ""
    index: int = 0


def split_path(path: str) -> tuple[Optional[list[Seg]], Optional[str]]:
    if not path or len(path.encode("utf-8")) > 4096:
        return None, "empty or oversized selector"
    out: list[Seg] = []
    index = 0
    length = len(path)
    while index < length:
        if path[index] == "/":
            return None, "empty selector segment"
        start = index
        while index < length and path[index] not in "/[":
            index += 1
        tag = path[start:index]
        if not tag or len(tag) > 1024:
            return None, "invalid selector tag"
        seg = Seg(tag=tag)
        if index < length and path[index] == "[":
            end = path.find("]", index + 1)
            if end < 0:
                return None, "unclosed selector predicate"
            body = path[index + 1 : end]
            index = end + 1
            if not body:
                return None, "empty selector predicate"
            if body.isdigit() or (body and all("0" <= ch <= "9" for ch in body)):
                if len(body) > 1 and body[0] == "0":
                    return None, "invalid selector index"
                ordinal = parse_u64(body, 10)
                if ordinal is None:
                    return None, "invalid selector index"
                seg.pred = "index"
                seg.index = int(ordinal)
            elif body.startswith("text()="):
                seg.pred = "text"
                seg.value = body[7:]
            elif body[0] == "@":
                eq = body.find("=")
                if eq <= 1:
                    return None, "invalid attribute predicate"
                seg.pred = "attr"
                seg.key = body[1:eq]
                seg.value = body[eq + 1 :]
            else:
                eq = body.find("=")
                if eq <= 0:
                    return None, "invalid child predicate"
                seg.pred = "child"
                seg.key = body[:eq]
                seg.value = body[eq + 1 :]
        out.append(seg)
        if index == length:
            break
        if path[index] != "/":
            return None, "trailing junk in selector"
        index += 1
        if index >= length:
            return None, "trailing slash in selector"
    if not out or len(out) > MAX_XML_DEPTH:
        return None, "selector depth rejected"
    return out, None


def _check_known_op_fields(obj: dict) -> list[str]:
    errors: list[str] = []
    for key in (
        "attr",
        "value",
        "xml",
        "mask",
        "dedupe_text",
        "dedupe_child",
        "dedupe_value",
        "match_child",
        "match_value",
    ):
        if key in obj and not isinstance(obj[key], str):
            errors.append(f"JSON: field '{key}' must be a string")
    for key in ("factor", "delta", "min", "max"):
        _number, _present, err = _take_number(obj, key)
        if err:
            errors.append(err)
    return errors


def _fill_op(obj: dict) -> tuple[Optional[PatchOp], list[str]]:
    errors = _check_known_op_fields(obj)
    op_name, err = _require_string(obj, "op", True)
    if err:
        errors.append(err)
    path, err = _require_string(obj, "path", True)
    if err:
        errors.append(err)
    if op_name is None or path is None:
        return None, errors
    if op_name not in OPS:
        errors.append(f"unknown op '{op_name}'")
    _segs, path_err = split_path(path)
    if path_err:
        errors.append(path_err)
    op = PatchOp(op=op_name, path=path)
    if "attr" in obj and isinstance(obj["attr"], str):
        op.has_attr = True
        op.attr = obj["attr"]
    if "value" in obj and isinstance(obj["value"], str):
        op.has_value = True
        op.value = obj["value"]
    if "xml" in obj and isinstance(obj["xml"], str):
        op.has_xml = True
        op.xml = obj["xml"]
    if "mask" in obj and isinstance(obj["mask"], str):
        op.has_mask = True
        op.mask = obj["mask"]
    if "dedupe_text" in obj and isinstance(obj["dedupe_text"], str):
        op.has_dedupe_text = True
        op.dedupe_text = obj["dedupe_text"]
    for key, attr_name in (
        ("dedupe_child", "dedupe_child"),
        ("dedupe_value", "dedupe_value"),
        ("match_child", "match_child"),
        ("match_value", "match_value"),
    ):
        if key in obj and isinstance(obj[key], str):
            setattr(op, attr_name, obj[key])
    for key, dest, flag in (
        ("factor", "factor", "has_factor"),
        ("delta", "delta", "has_delta"),
        ("min", "min_value", "has_min"),
        ("max", "max_value", "has_max"),
    ):
        number, present, err = _take_number(obj, key)
        if err:
            continue
        if present and number is not None:
            setattr(op, dest, number)
            setattr(op, flag, True)
    if op.has_min and op.has_max and op.min_value > op.max_value:
        errors.append("min exceeds max")
    if op.op == "set_attr":
        if not op.has_attr or not op.attr or not op.has_value:
            errors.append("set_attr missing attr or value")
    elif op.op == "scale_attr":
        if not op.attr or not op.has_factor:
            errors.append("scale_attr missing attr or factor")
        elif not math.isfinite(op.factor):
            errors.append("factor must be a finite number")
    elif op.op == "add_attr":
        if not op.attr or not op.has_delta:
            errors.append("add_attr missing attr or delta")
        elif not math.isfinite(op.delta):
            errors.append("delta must be a finite number")
    elif op.op == "set_text":
        if not op.has_value:
            errors.append("set_text missing value")
    elif op.op in ("bitset_set", "bitset_clear"):
        if not op.has_mask:
            errors.append("bitset missing mask")
        elif parse_mask(op.mask) is None:
            errors.append("bad bitset mask")
    elif op.op == "append_child":
        if not op.has_xml:
            errors.append("append_child missing xml")
        else:
            _node, xml_err = extract_element(op.xml)
            if xml_err:
                errors.append(xml_err)
    elif op.op == "upsert_item":
        if not op.match_child or not op.has_xml:
            errors.append("upsert_item missing match or xml")
        elif op.has_xml:
            _node, xml_err = extract_element(op.xml)
            if xml_err:
                errors.append(xml_err)
    if op.has_min and not math.isfinite(op.min_value):
        errors.append("min must be a finite number")
    if op.has_max and not math.isfinite(op.max_value):
        errors.append("max must be a finite number")
    if errors:
        return None, errors
    return op, []


def parse_patch_text(text: str, source_path: str, display_path: str = "") -> tuple[Optional[PatchDocument], list[str]]:
    if len(text.encode("utf-8")) > MAX_DOCUMENT_BYTES:
        return None, ["JSON: document exceeds size limit"]
    try:
        source_bytes = len(source_path.encode("utf-8"))
    except UnicodeEncodeError:
        return None, ["JSON: source path too long"]
    if source_path and source_bytes > 4096:
        return None, ["JSON: source path too long"]
    if "\0" in source_path:
        return None, ["JSON: NUL in source path"]
    if text.startswith("\ufeff"):
        return None, ["JSON: invalid leading byte"]
    root, err = parse_json_text(text)
    if err:
        return None, [err]
    if not isinstance(root, dict):
        return None, ["JSON: patch must be an object"]
    errors: list[str] = []
    schema, schema_err = _require_string(root, "schema", True)
    if schema_err:
        errors.append(schema_err)
    elif schema != SCHEMA_ID:
        errors.append("schema must be vise.xml_patch.v1")
    mod, mod_err = _require_string(root, "mod", True)
    if mod_err:
        errors.append(mod_err)
    elif mod is not None and (mod == "" or len(mod.encode("utf-8")) > 256):
        errors.append("JSON: mod name missing or too long")
    target_raw, target_err = _require_string(root, "target", True)
    target = ""
    if target_err:
        errors.append(target_err)
    elif target_raw is not None:
        normalized = normalize_vfs_path(target_raw)
        if normalized is None:
            errors.append("target rejected by virtual path rules")
        else:
            target = normalized
    priority = 0
    if "priority" in root:
        raw_priority = root["priority"]
        if not _is_json_int(raw_priority):
            errors.append("JSON: priority must be an integer")
        elif raw_priority < INT_MIN or raw_priority > INT_MAX:
            errors.append("JSON: priority out of range")
        else:
            priority = int(raw_priority)
    ops_value = root.get("ops", None)
    ops: list[PatchOp] = []
    if not isinstance(ops_value, list):
        errors.append("JSON: ops must be an array")
    elif len(ops_value) > MAX_OPS:
        errors.append("JSON: too many ops")
    else:
        for index, item in enumerate(ops_value):
            if not isinstance(item, dict):
                errors.append(f"ops[{index}]: JSON: op must be an object")
                continue
            op, op_errors = _fill_op(item)
            if op_errors:
                for op_err in op_errors:
                    errors.append(f"ops[{index}]: {op_err}")
                continue
            if op is not None:
                ops.append(op)
    if errors or schema is None or mod is None or not target:
        return None, errors
    return (
        PatchDocument(
            schema=schema,
            mod=mod,
            priority=priority,
            target=target,
            source_path=source_path,
            ops=ops,
            display_path=display_path or source_path,
        ),
        [],
    )


def display_path(path: Path) -> str:
    resolved = path.resolve()
    try:
        relative = resolved.relative_to(Path.cwd().resolve())
    except ValueError:
        return resolved.as_posix()
    text = relative.as_posix()
    return text or resolved.as_posix()


def discover_vpatch_files(raw: str) -> tuple[list[Path], list[str]]:
    path = Path(raw)
    if not path.exists():
        return [], [f"path not found: {raw}"]
    if path.is_file():
        if not path.name.endswith(".vpatch.json"):
            return [], [f"not a .vpatch.json file: {display_path(path)}"]
        return [path], []
    if not path.is_dir():
        return [], [f"not a file or directory: {raw}"]
    found: list[Path] = []
    for dirpath, dirnames, filenames in os.walk(path, followlinks=False):
        dirnames.sort()
        for name in sorted(filenames):
            if name.endswith(".vpatch.json"):
                found.append(Path(dirpath) / name)
    return found, []


def read_utf8(path: Path) -> tuple[Optional[str], Optional[str]]:
    try:
        data = path.read_bytes()
    except OSError as exc:
        return None, f"cannot read file: {exc}"
    if len(data) > MAX_DOCUMENT_BYTES:
        return None, "JSON: document exceeds size limit"
    if data.startswith(b"\xef"):
        return None, "JSON: invalid leading byte"
    if b"\x00" in data:
        return None, "JSON: NUL byte"
    try:
        return data.decode("utf-8"), None
    except UnicodeDecodeError:
        return None, "JSON: invalid UTF-8"


def load_patch_file(path: Path) -> tuple[Optional[PatchDocument], list[str]]:
    text, err = read_utf8(path)
    shown = display_path(path)
    if err or text is None:
        return None, [err or "cannot read file"]
    source = path.resolve().as_posix()
    return parse_patch_text(text, source, shown)


def cmd_validate(raw_paths: list[str]) -> int:
    files: list[Path] = []
    preamble: list[str] = []
    for raw in raw_paths:
        found, errors = discover_vpatch_files(raw)
        preamble.extend(errors)
        files.extend(found)
    if preamble:
        for message in preamble:
            print(f"error: {message}")
        return 1
    if not files:
        print("error: no .vpatch.json files found")
        return 1
    error_count = 0
    for path in files:
        _doc, errors = load_patch_file(path)
        shown = display_path(path)
        if errors:
            error_count += len(errors)
            for message in errors:
                print(f"error {shown}: {message}")
        else:
            print(f"ok {shown}")
    print(f"{len(files)} file(s), {error_count} error(s)")
    return 1 if error_count else 0


def _note_destructive(
    conflicts: list[Conflict],
    writers: dict[tuple[str, str], str],
    target: str,
    path: str,
    field_name: str,
    mod: str,
    detail: str,
) -> None:
    key = (path, field_name)
    earlier = writers.get(key)
    if earlier is not None and earlier != mod:
        conflicts.append(
            Conflict(
                target=target,
                path=path,
                field=field_name,
                mod_a=earlier,
                mod_b=mod,
                detail=detail,
            )
        )
    writers[key] = mod


@dataclass
class _BitTouch:
    mod: str
    sets: int = 0
    clears: int = 0


def _note_bits(
    conflicts: list[Conflict],
    touches_map: dict[tuple[str, str], list[_BitTouch]],
    target: str,
    path: str,
    field_name: str,
    mod: str,
    setting: bool,
    mask: int,
) -> None:
    key = (path, field_name)
    touches = touches_map.setdefault(key, [])
    for touch in touches:
        if touch.mod == mod:
            continue
        overlap = (mask & touch.clears) if setting else (mask & touch.sets)
        if overlap:
            conflicts.append(
                Conflict(
                    target=target,
                    path=path,
                    field=field_name,
                    mod_a=touch.mod,
                    mod_b=mod,
                    detail="bitset overlap",
                )
            )
    for touch in touches:
        if touch.mod == mod:
            if setting:
                touch.sets |= mask
            else:
                touch.clears |= mask
            return
    created = _BitTouch(mod=mod)
    if setting:
        created.sets = mask
    else:
        created.clears = mask
    touches.append(created)


def find_conflicts(docs: list[PatchDocument]) -> list[Conflict]:
    grouped: dict[str, list[PatchDocument]] = {}
    for doc in docs:
        grouped.setdefault(doc.target, []).append(doc)
    conflicts: list[Conflict] = []
    for target in sorted(grouped):
        writers: dict[tuple[str, str], str] = {}
        bits: dict[tuple[str, str], list[_BitTouch]] = {}
        for doc in sort_patches(grouped[target]):
            for op in doc.ops:
                if op.op == "set_attr":
                    _note_destructive(conflicts, writers, target, op.path, "@" + op.attr, doc.mod, "set_attr")
                elif op.op == "set_text":
                    _note_destructive(conflicts, writers, target, op.path, "#text", doc.mod, "set_text")
                elif op.op == "remove_node":
                    _note_destructive(conflicts, writers, target, op.path, "#node", doc.mod, "remove_node")
                elif op.op in ("bitset_set", "bitset_clear"):
                    field_name = "@" + op.attr if op.has_attr and op.attr else "#text"
                    mask = parse_mask(op.mask)
                    if mask is None:
                        continue
                    _note_bits(
                        conflicts,
                        bits,
                        target,
                        op.path,
                        field_name,
                        doc.mod,
                        op.op == "bitset_set",
                        mask,
                    )
    return conflicts


def load_documents(raw_paths: list[str], *, directories_only: bool) -> tuple[list[PatchDocument], list[str], int]:
    files: list[Path] = []
    fatal: list[str] = []
    for raw in raw_paths:
        path = Path(raw)
        if directories_only:
            if not path.exists():
                fatal.append(f"path not found: {raw}")
                continue
            if not path.is_dir():
                fatal.append(f"conflicts expects a directory: {raw}")
                continue
        found, errors = discover_vpatch_files(raw)
        fatal.extend(errors)
        files.extend(found)
    if fatal:
        return [], fatal, 0
    if not files:
        return [], ["no .vpatch.json files found"], 0
    docs: list[PatchDocument] = []
    messages: list[str] = []
    error_count = 0
    for path in files:
        doc, errors = load_patch_file(path)
        if errors:
            error_count += len(errors)
            shown = display_path(path)
            for message in errors:
                messages.append(f"error {shown}: {message}")
            continue
        if doc is not None:
            docs.append(doc)
    return docs, messages, error_count


def cmd_conflicts(raw_dirs: list[str], *, fail_on_conflict: bool) -> int:
    docs, messages, error_count = load_documents(raw_dirs, directories_only=True)
    for message in messages:
        print(message if message.startswith("error ") else f"error: {message}")
    if error_count or not docs and messages:
        if error_count:
            conflicts = find_conflicts(docs)
            for conflict in conflicts:
                print(conflict.format_line())
            print(f"conflicts: {len(conflicts)}")
        return 1
    conflicts = find_conflicts(docs)
    for conflict in conflicts:
        print(conflict.format_line())
    print(f"conflicts: {len(conflicts)}")
    if fail_on_conflict and conflicts:
        return 1
    return 0


# --- XML model and patch apply (preview). Mirrors xml_patch_engine.hpp. ---


@dataclass
class XmlAttr:
    name: str
    value: str
    quote: str = '"'


@dataclass
class XmlNode:
    kind: str = KIND_ELEMENT
    name: str = ""
    text: str = ""
    attrs: list[XmlAttr] = field(default_factory=list)
    children: list["XmlNode"] = field(default_factory=list)
    self_closing: bool = False
    space_before_end: bool = False
    id: int = 0


class XmlParser:
    def __init__(self, text: str) -> None:
        self.input = text
        self.index = 0
        self.nodes = 0
        self.next_id = 1
        self.error = ""

    def fail_at(self, message: str) -> bool:
        self.error = f"XML: {message} at line {self._line_number()}"
        return False

    def _line_number(self) -> int:
        line = 1
        end = min(self.index, len(self.input))
        for index in range(end):
            if self.input[index] == "\n":
                line += 1
        return line

    def _bump(self) -> bool:
        self.nodes += 1
        if self.nodes > MAX_XML_NODES:
            self.error = "XML: node limit exceeded"
            return False
        return True

    def _starts(self, prefix: str) -> bool:
        return self.input.startswith(prefix, self.index)

    def skip_ws(self) -> None:
        while self.index < len(self.input) and self.input[self.index] in _WS:
            self.index += 1

    def _read_name(self) -> Optional[str]:
        if self.index >= len(self.input):
            return None
        ch = self.input[self.index]
        code = ord(ch)
        if not (("A" <= ch <= "Z") or ("a" <= ch <= "z") or ch in "_:" or code >= 0x80):
            return None
        start = self.index
        self.index += 1
        while self.index < len(self.input):
            cur = self.input[self.index]
            cur_code = ord(cur)
            if not (
                ("A" <= cur <= "Z")
                or ("a" <= cur <= "z")
                or ("0" <= cur <= "9")
                or cur in "_:.-"
                or cur_code >= 0x80
            ):
                break
            self.index += 1
        if self.index - start > 1024:
            return None
        return self.input[start : self.index]

    def _push(self, stack: list[XmlNode], document: XmlNode, child: XmlNode) -> bool:
        kids = document.children if not stack else stack[-1].children
        if len(kids) >= MAX_XML_NODES:
            self.error = "XML: node limit exceeded"
            return False
        kids.append(child)
        return True

    def parse_document(self) -> Optional[XmlNode]:
        document = XmlNode(kind=KIND_ELEMENT, name="")
        if self.input.startswith("\ufeff"):
            self.fail_at("rejected byte order mark or non-UTF8 markup")
            return None
        if "\0" in self.input:
            self.fail_at("NUL byte")
            return None
        stack: list[XmlNode] = []
        while self.index < len(self.input):
            if self.input[self.index] != "<":
                node = XmlNode(kind=KIND_TEXT)
                text, ok = self._read_decoded("<")
                if not ok:
                    return None
                node.text = text
                if node.text:
                    if not self._bump() or not self._push(stack, document, node):
                        return None
                continue
            if self._starts("<!--"):
                node = XmlNode(kind=KIND_COMMENT)
                self.index += 4
                end = self.input.find("-->", self.index)
                if end < 0:
                    self.fail_at("unclosed comment")
                    return None
                node.text = self.input[self.index : end]
                self.index = end + 3
                if not self._bump() or not self._push(stack, document, node):
                    return None
                continue
            if self._starts("<![CDATA["):
                node = XmlNode(kind=KIND_CDATA)
                self.index += 9
                end = self.input.find("]]>", self.index)
                if end < 0:
                    self.fail_at("unclosed CDATA")
                    return None
                node.text = self.input[self.index : end]
                self.index = end + 3
                if not self._bump() or not self._push(stack, document, node):
                    return None
                continue
            if self._starts("<?"):
                node = XmlNode(kind=KIND_PI)
                self.index += 2
                end = self.input.find("?>", self.index)
                if end < 0:
                    self.fail_at("unclosed processing instruction")
                    return None
                node.text = self.input[self.index : end]
                self.index = end + 2
                if not self._bump() or not self._push(stack, document, node):
                    return None
                continue
            if self._starts("</"):
                self.index += 2
                name = self._read_name()
                if name is None:
                    self.fail_at("invalid end tag")
                    return None
                self.skip_ws()
                if self.index >= len(self.input) or self.input[self.index] != ">":
                    self.fail_at("unclosed end tag")
                    return None
                self.index += 1
                if not stack:
                    self.fail_at("end tag without an open element")
                    return None
                if stack[-1].name != name:
                    self.error = f"XML: expected </{stack[-1].name}> but found </{name}>"
                    return None
                finished = stack.pop()
                if not self._push(stack, document, finished):
                    return None
                continue
            if self._starts("<!"):
                node = XmlNode(kind=KIND_MISC)
                end = self.input.find(">", self.index)
                if end < 0:
                    self.fail_at("unclosed declaration")
                    return None
                node.text = self.input[self.index : end + 1]
                self.index = end + 1
                if not self._bump() or not self._push(stack, document, node):
                    return None
                continue
            element = XmlNode(kind=KIND_ELEMENT)
            if not self._parse_start(element):
                return None
            if not self._bump():
                return None
            element.id = self.next_id
            self.next_id += 1
            if element.self_closing:
                if not self._push(stack, document, element):
                    return None
                continue
            if len(stack) >= MAX_XML_DEPTH:
                self.fail_at("nesting exceeds 128")
                return None
            stack.append(element)
        if stack:
            self.error = "XML: unclosed element " + stack[-1].name
            return None
        return document

    def _parse_start(self, element: XmlNode) -> bool:
        if self.index >= len(self.input) or self.input[self.index] != "<":
            return self.fail_at("expected start tag")
        self.index += 1
        name = self._read_name()
        if name is None:
            return self.fail_at("invalid tag name")
        element.name = name
        while self.index < len(self.input):
            spaced = self.input[self.index] in _WS
            self.skip_ws()
            if self.index >= len(self.input):
                return self.fail_at("unclosed start tag")
            ch = self.input[self.index]
            if ch == ">":
                element.space_before_end = False
                self.index += 1
                element.self_closing = False
                return True
            if ch == "/":
                element.space_before_end = spaced
                self.index += 1
                if self.index >= len(self.input) or self.input[self.index] != ">":
                    return self.fail_at("malformed empty-element tag")
                self.index += 1
                element.self_closing = True
                return True
            if len(element.attrs) >= MAX_ATTRS:
                return self.fail_at("too many attributes")
            attr_name = self._read_name()
            if attr_name is None:
                return self.fail_at("invalid attribute name")
            for existing in element.attrs:
                if existing.name == attr_name:
                    return self.fail_at("duplicate attribute")
            self.skip_ws()
            if self.index >= len(self.input) or self.input[self.index] != "=":
                return self.fail_at("expected '=' after attribute")
            self.index += 1
            self.skip_ws()
            if self.index >= len(self.input) or self.input[self.index] not in "\"'":
                return self.fail_at("expected quoted attribute value")
            quote = self.input[self.index]
            self.index += 1
            decoded, ok = self._read_decoded(quote)
            if not ok:
                return False
            if self.index >= len(self.input) or self.input[self.index] != quote:
                return self.fail_at("unterminated attribute")
            self.index += 1
            element.attrs.append(XmlAttr(attr_name, decoded, quote))
        return self.fail_at("unclosed start tag")

    def _read_decoded(self, terminator: str) -> tuple[str, bool]:
        chars: list[str] = []
        while self.index < len(self.input):
            ch = self.input[self.index]
            if ch == terminator:
                return "".join(chars), True
            if ch == "<":
                self.fail_at("bare '<' in text")
                return "", False
            if ch == "&":
                self.index += 1
                decoded, ok = self._read_entity()
                if not ok:
                    return "", False
                chars.append(decoded)
                continue
            chars.append(ch)
            self.index += 1
        if terminator == "<":
            return "".join(chars), True
        self.fail_at("unterminated text")
        return "", False

    def _read_entity(self) -> tuple[str, bool]:
        semi = self.input.find(";", self.index)
        if semi < 0 or semi - self.index > 16:
            self.fail_at("malformed entity")
            return "", False
        body = self.input[self.index : semi]
        self.index = semi + 1
        named = {"amp": "&", "lt": "<", "gt": ">", "quot": '"', "apos": "'"}
        if body in named:
            return named[body], True
        if not body or body[0] != "#":
            self.fail_at("unknown entity")
            return "", False
        if len(body) >= 2 and body[1] in "xX":
            code = parse_u64(body[2:], 16)
        else:
            code = parse_u64(body[1:], 10)
        if code is None:
            self.fail_at("bad numeric entity")
            return "", False
        if code == 0 or code > 0x10FFFF or 0xD800 <= code <= 0xDFFF:
            self.fail_at("illegal numeric entity")
            return "", False
        return chr(code), True


def _append_escaped_text(out: list[str], text: str) -> None:
    for ch in text:
        if ch == "&":
            out.append("&amp;")
        elif ch == "<":
            out.append("&lt;")
        elif ch == ">":
            out.append("&gt;")
        else:
            out.append(ch)


def _append_escaped_attr(out: list[str], text: str, quote: str) -> None:
    for ch in text:
        if ch == "&":
            out.append("&amp;")
        elif ch == "<":
            out.append("&lt;")
        elif ch == ">":
            out.append("&gt;")
        elif ch == '"' and quote == '"':
            out.append("&quot;")
        elif ch == "'" and quote == "'":
            out.append("&apos;")
        else:
            out.append(ch)


def write_node(node: XmlNode, out: list[str]) -> None:
    if node.kind == KIND_TEXT:
        _append_escaped_text(out, node.text)
        return
    if node.kind == KIND_COMMENT:
        out.append("<!--")
        out.append(node.text)
        out.append("-->")
        return
    if node.kind == KIND_CDATA:
        out.append("<![CDATA[")
        out.append(node.text)
        out.append("]]>")
        return
    if node.kind == KIND_PI:
        out.append("<?")
        out.append(node.text)
        out.append("?>")
        return
    if node.kind == KIND_MISC:
        out.append(node.text)
        return
    out.append("<")
    out.append(node.name)
    for attr in node.attrs:
        out.append(" ")
        out.append(attr.name)
        out.append("=")
        out.append(attr.quote)
        _append_escaped_attr(out, attr.value, attr.quote)
        out.append(attr.quote)
    if node.self_closing and not node.children:
        if node.space_before_end:
            out.append(" ")
        out.append("/>")
        return
    out.append(">")
    for child in node.children:
        write_node(child, out)
    out.append("</")
    out.append(node.name)
    out.append(">")


def write_document(document: XmlNode) -> str:
    out: list[str] = []
    for child in document.children:
        write_node(child, out)
    return "".join(out)


def direct_text(node: XmlNode) -> str:
    parts: list[str] = []
    for child in node.children:
        if child.kind == KIND_TEXT:
            parts.append(child.text)
    return trim_ws("".join(parts))


def _whitespace_only(node: XmlNode) -> bool:
    return node.kind == KIND_TEXT and trim_ws(node.text) == ""


def parse_xml_document(text: str) -> tuple[Optional[XmlNode], Optional[str]]:
    if len(text.encode("utf-8")) > MAX_DOCUMENT_BYTES:
        return None, "XML: document exceeds 16 MiB"
    parser = XmlParser(text)
    document = parser.parse_document()
    if document is None:
        return None, parser.error or "XML: parse failed"
    return document, None


def extract_element(fragment: str) -> tuple[Optional[XmlNode], Optional[str]]:
    if len(fragment.encode("utf-8")) > MAX_DOCUMENT_BYTES:
        return None, "XML: fragment exceeds size limit"
    document, err = parse_xml_document(fragment)
    if document is None:
        return None, err or "XML: parse failed"
    found: Optional[XmlNode] = None
    for child in document.children:
        if child.kind == KIND_TEXT and trim_ws(child.text) == "":
            continue
        if child.kind != KIND_ELEMENT or found is not None:
            return None, "XML: fragment must contain one element"
        found = child
    if found is None:
        return None, "XML: fragment must contain one element"
    return found, None


def _predicate_matches(node: XmlNode, seg: Seg) -> bool:
    if seg.pred in ("none", "index"):
        return True
    if seg.pred == "text":
        return direct_text(node) == seg.value
    if seg.pred == "attr":
        for attr in node.attrs:
            if attr.name == seg.key and attr.value == seg.value:
                return True
        return False
    for child in node.children:
        if child.kind == KIND_ELEMENT and child.name == seg.key and direct_text(child) == seg.value:
            return True
    return False


def _find_child(parent: XmlNode, seg: Seg) -> Optional[int]:
    seen = 0
    for index, child in enumerate(parent.children):
        if child.kind != KIND_ELEMENT or child.name != seg.tag:
            continue
        if seg.pred == "index":
            matched = seen == seg.index
            seen += 1
        else:
            matched = _predicate_matches(child, seg)
        if matched:
            return index
    return None


def _locate(document: XmlNode, segs: list[Seg]) -> Optional[tuple[XmlNode, int, XmlNode]]:
    parent = document
    found_index = 0
    for depth, seg in enumerate(segs):
        found = _find_child(parent, seg)
        if found is None:
            return None
        found_index = found
        if depth + 1 == len(segs):
            return parent, found_index, parent.children[found_index]
        parent = parent.children[found_index]
    return None


def _find_attr(node: XmlNode, name: str) -> Optional[XmlAttr]:
    for attr in node.attrs:
        if attr.name == name:
            return attr
    return None


def _replace_text(node: XmlNode, value: str) -> None:
    node.children.clear()
    node.self_closing = False
    if value:
        node.children.append(XmlNode(kind=KIND_TEXT, text=value))


def _parse_finite_double(text: str) -> Optional[float]:
    trimmed = trim_ws(text)
    if not trimmed or len(trimmed) > 128:
        return None
    # from_chars subject: optional '-', digits, optional fraction and exponent.
    # No leading '+', no hex float, no trailing junk.
    index = 0
    if trimmed[0] == "-":
        index = 1
        if index >= len(trimmed):
            return None
    saw_digit = False
    while index < len(trimmed) and "0" <= trimmed[index] <= "9":
        saw_digit = True
        index += 1
    if index < len(trimmed) and trimmed[index] == ".":
        index += 1
        while index < len(trimmed) and "0" <= trimmed[index] <= "9":
            saw_digit = True
            index += 1
    if not saw_digit:
        return None
    if index < len(trimmed) and trimmed[index] in "eE":
        index += 1
        if index < len(trimmed) and trimmed[index] in "+-":
            index += 1
        exp_digits = False
        while index < len(trimmed) and "0" <= trimmed[index] <= "9":
            exp_digits = True
            index += 1
        if not exp_digits:
            return None
    if index != len(trimmed):
        return None
    try:
        value = float(trimmed)
    except ValueError:
        return None
    if not math.isfinite(value):
        return None
    return value


def format_finite_double(value: float) -> str:
    if not math.isfinite(value):
        return ""
    return format(value, ".15g")


def _mutate_number(storage: str, op: PatchOp, scale: bool) -> Optional[str]:
    current = _parse_finite_double(storage)
    if current is None:
        return None
    nxt = (current * op.factor) if scale else (current + op.delta)
    if not math.isfinite(nxt):
        return None
    if op.has_min and nxt < op.min_value:
        nxt = op.min_value
    if op.has_max and nxt > op.max_value:
        nxt = op.max_value
    if not math.isfinite(nxt):
        return None
    text = format_finite_double(nxt)
    return text or None


def _element_has_hex_flag(node: XmlNode) -> bool:
    for attr in node.attrs:
        if attr.name == "hex" and attr.value == "1":
            return True
    return False


@dataclass
class _BitFormat:
    kind: str = "decimal"  # decimal, hex8, prefixed
    width: int = 1


def _is_hex_digit(ch: str) -> bool:
    return _hex_value(ch) >= 0


def decode_bitset(node: XmlNode, raw: str) -> Optional[tuple[_BitFormat, int]]:
    text = trim_ws(raw)
    if not text or len(text) > 32:
        return None
    hex_flag = _element_has_hex_flag(node)
    prefixed = len(text) >= 2 and text[0] == "0" and text[1] in "xX"
    fixed8 = len(text) == 8 and all(_is_hex_digit(ch) for ch in text)
    fmt = _BitFormat()
    if hex_flag:
        fmt.kind = "hex8"
        fmt.width = 8
        digits = text[2:] if prefixed else text
        value = parse_u64(digits, 16)
        if value is None:
            return None
        return fmt, value
    if prefixed:
        fmt.kind = "prefixed"
        digits = text[2:]
        fmt.width = len(digits)
        value = parse_u64(digits, 16)
        if value is None:
            return None
        return fmt, value
    if fixed8:
        fmt.kind = "hex8"
        fmt.width = 8
        value = parse_u64(text, 16)
        if value is None:
            return None
        return fmt, value
    fmt.kind = "decimal"
    fmt.width = len(text)
    value = parse_u64(text, 10)
    if value is None:
        return None
    return fmt, value


def _format_hex_width(value: int, width: int) -> str:
    if width < 1:
        width = 1
    if width > 16:
        width = 16
    digits = "0123456789ABCDEF"
    chars = ["0"] * width
    for index in range(width):
        shift = (width - 1 - index) * 4
        chars[index] = digits[(value >> shift) & 0xF]
    return "".join(chars)


def encode_bitset(fmt: _BitFormat, value: int) -> str:
    if fmt.kind == "decimal":
        return str(value)
    width = fmt.width
    needed = 1
    probe = value
    while probe > 0xF:
        probe >>= 4
        needed += 1
    if needed > width:
        width = needed
    if fmt.kind == "hex8" and width < 8:
        width = 8
    digits = _format_hex_width(value, width)
    if fmt.kind == "prefixed":
        return "0x" + digits
    return digits


def _child_text_equals(parent: XmlNode, child_name: str, expected: str) -> bool:
    for child in parent.children:
        if child.kind == KIND_ELEMENT and child.name == child_name and direct_text(child) == expected:
            return True
    return False


def _append_formatted(parent: XmlNode, child: XmlNode) -> None:
    parent.self_closing = False
    if parent.children and _whitespace_only(parent.children[-1]):
        indent = "\n"
        for index in range(len(parent.children) - 1, -1, -1):
            if parent.children[index].kind == KIND_ELEMENT:
                if index > 0 and parent.children[index - 1].kind == KIND_TEXT:
                    indent = parent.children[index - 1].text
                break
        pad = XmlNode(kind=KIND_TEXT, text=indent)
        # Pad first, then the element, both before the trailing whitespace.
        parent.children.insert(len(parent.children) - 1, pad)
        parent.children.insert(len(parent.children) - 1, child)
        return
    parent.children.append(child)


def _apply_one(document: XmlNode, op: PatchOp) -> None:
    segs, err = split_path(op.path)
    if err or segs is None:
        return
    hit = _locate(document, segs)
    if hit is None:
        return
    parent, index, node = hit
    if op.op == "set_attr":
        if not op.has_attr or not op.attr or not op.has_value:
            return
        attr = _find_attr(node, op.attr)
        if attr is None:
            node.attrs.append(XmlAttr(op.attr, op.value, '"'))
        else:
            attr.value = op.value
        return
    if op.op in ("scale_attr", "add_attr"):
        scale = op.op == "scale_attr"
        if not op.attr or (scale and not op.has_factor) or (not scale and not op.has_delta):
            return
        if (scale and not math.isfinite(op.factor)) or (not scale and not math.isfinite(op.delta)):
            return
        if (op.has_min and not math.isfinite(op.min_value)) or (op.has_max and not math.isfinite(op.max_value)):
            return
        attr = _find_attr(node, op.attr)
        if attr is None:
            return
        updated = _mutate_number(attr.value, op, scale)
        if updated is None:
            return
        attr.value = updated
        return
    if op.op == "set_text":
        if not op.has_value:
            return
        _replace_text(node, op.value)
        return
    if op.op in ("bitset_set", "bitset_clear"):
        if not op.has_mask:
            return
        mask = parse_mask(op.mask)
        if mask is None:
            return
        on_attr = op.has_attr and bool(op.attr)
        if on_attr:
            attr = _find_attr(node, op.attr)
            if attr is None:
                return
            current = attr.value
        else:
            attr = None
            current = direct_text(node)
        decoded = decode_bitset(node, current)
        if decoded is None:
            return
        fmt, value = decoded
        if op.op == "bitset_set":
            value |= mask
        else:
            value &= (mask ^ ((1 << 64) - 1))
        encoded = encode_bitset(fmt, value)
        if on_attr and attr is not None:
            attr.value = encoded
        else:
            _replace_text(node, encoded)
        return
    if op.op == "append_child":
        if not op.has_xml:
            return
        child, xml_err = extract_element(op.xml)
        if xml_err or child is None:
            return
        duplicate = False
        if op.has_dedupe_text:
            for existing in node.children:
                if existing.kind == KIND_ELEMENT and direct_text(existing) == op.dedupe_text:
                    duplicate = True
                    break
        if not duplicate and op.dedupe_child:
            for existing in node.children:
                if existing.kind == KIND_ELEMENT and _child_text_equals(existing, op.dedupe_child, op.dedupe_value):
                    duplicate = True
                    break
        if duplicate:
            return
        _append_formatted(node, child)
        return
    if op.op == "remove_node":
        del parent.children[index]
        return
    if op.op == "upsert_item":
        if not op.match_child or not op.has_xml:
            return
        incoming, xml_err = extract_element(op.xml)
        if xml_err or incoming is None:
            return
        for child_index, child in enumerate(node.children):
            if (
                child.kind == KIND_ELEMENT
                and child.name == incoming.name
                and _child_text_equals(child, op.match_child, op.match_value)
            ):
                incoming.id = child.id
                node.children[child_index] = incoming
                return
        _append_formatted(node, incoming)


def apply_patches(xml_text: str, docs: list[PatchDocument]) -> tuple[bool, str, Optional[str]]:
    document, err = parse_xml_document(xml_text)
    if document is None:
        return False, "", err or "XML: parse failed"
    for doc in sort_patches(docs):
        for op in doc.ops:
            _apply_one(document, op)
    return True, write_document(document), None


def _read_xml_file(path: Path) -> tuple[Optional[str], Optional[str]]:
    try:
        data = path.read_bytes()
    except OSError as exc:
        return None, f"cannot read file: {exc}"
    if len(data) > MAX_DOCUMENT_BYTES:
        return None, "XML: document exceeds 16 MiB"
    if data.startswith(b"\xef"):
        return None, "XML: rejected byte order mark or non-UTF8 markup"
    if b"\x00" in data:
        return None, "XML: NUL byte"
    try:
        return data.decode("utf-8"), None
    except UnicodeDecodeError:
        return None, "XML: invalid UTF-8"


def unified_diff_text(original: str, patched: str, label: str) -> str:
    lines = list(
        difflib.unified_diff(
            original.splitlines(),
            patched.splitlines(),
            fromfile=label,
            tofile=label + ".patched",
            lineterm="",
        )
    )
    if not lines:
        return ""
    return "\n".join(lines) + "\n"


def cmd_preview(base: str, raw_paths: list[str], out_path: Optional[str]) -> int:
    base_path = Path(base)
    if not base_path.is_file():
        print(f"error: base XML not found: {base}")
        return 1
    docs, messages, error_count = load_documents(raw_paths, directories_only=False)
    for message in messages:
        print(message if message.startswith("error ") else f"error: {message}")
    if error_count or (messages and not docs):
        return 1
    wanted = _ascii_lower(base_path.name)
    matching = [doc for doc in docs if target_filename(doc.target) == wanted]
    if not matching:
        seen = ", ".join(sorted({doc.target for doc in docs})) or "(none)"
        print(f"error: no patches match base file '{base_path.name}'")
        print(f"error: targets seen: {seen}")
        return 1
    xml_text, xml_err = _read_xml_file(base_path)
    if xml_err or xml_text is None:
        print(f"error: {xml_err}")
        return 1
    ok, patched, apply_err = apply_patches(xml_text, matching)
    if not ok:
        print(f"error: {apply_err}")
        return 1
    diff = unified_diff_text(xml_text, patched, base_path.name)
    if out_path:
        destination = Path(out_path)
        parent = destination.parent
        if str(parent) not in ("", ".") and not parent.exists():
            print(f"error: output directory not found: {parent}")
            return 1
        try:
            destination.write_text(diff, encoding="utf-8", newline="\n")
        except OSError as exc:
            print(f"error: cannot write diff: {exc}")
            return 1
        print(f"wrote {display_path(destination)}")
        return 0
    sys.stdout.write(diff)
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="vpatch_check",
        description=(
            "Validate vise.xml_patch.v1 files, report multi-mod conflicts, "
            "and preview the merged XML offline."
        ),
    )
    sub = parser.add_subparsers(dest="command", required=True)

    validate = sub.add_parser("validate", help="schema-check .vpatch.json files")
    validate.add_argument("paths", nargs="+", help="patch files or directories to scan")

    conflicts = sub.add_parser("conflicts", help="report destructive multi-mod overlaps")
    conflicts.add_argument("dirs", nargs="+", help="directories to scan recursively")
    conflicts.add_argument(
        "--fail-on-conflict",
        action="store_true",
        help="exit 1 when a destructive overlap is reported",
    )

    preview = sub.add_parser("preview", help="apply matching patches and print a unified diff")
    preview.add_argument("--base", required=True, help="stock XML file to patch in memory")
    preview.add_argument("--out", help="write the unified diff to this file")
    preview.add_argument("paths", nargs="+", help="patch files or directories")
    return parser


def main(argv: Optional[list[str]] = None) -> int:
    _configure_stdio()
    parser = build_parser()
    args = parser.parse_args(argv)
    if args.command == "validate":
        return cmd_validate(args.paths)
    if args.command == "conflicts":
        return cmd_conflicts(args.dirs, fail_on_conflict=args.fail_on_conflict)
    if args.command == "preview":
        return cmd_preview(args.base, args.paths, args.out)
    return 2


if __name__ == "__main__":
    sys.exit(main())
