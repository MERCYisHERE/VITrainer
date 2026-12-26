#!/usr/bin/env python3
"""Build copyright-safe ``vise.tuning_meta.v1`` datasets from schema extracts.

Reads structural summaries only. Raw dialogue, text-node values, and XML
bodies are dropped. A row is ``entry_kind=file`` only when its ``vfs_path``
is a real ``common:/``, ``platform:/``, or ``commoncrc:/`` path. PSIN structs
that do not have one stay ``entry_kind=psin_schema`` with an empty
``vfs_path`` and no ``patch_example``, so a portal patch target is never
``""``.

Those tags live in ``source_notes`` (and struct hashes in ``vi_hash`` /
``struct_hash=`` / ``byte_size=``) because ``scripts/build-docs-site.py``
rejects keys outside ``docs/tuning-meta/schema.json``.

  python tools/build_tuning_meta_from_extract.py ^
    --xml-schemas xml.json --psin-schemas psin.json ^
    --dict joaat.json --vfs-map vfs.json --out-dir out

Stdlib only. Python 3.10+.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any, Iterable, Optional


SCHEMA = "vise.tuning_meta.v1"
ENTRY_KIND_FILE = "file"
ENTRY_KIND_PSIN = "psin_schema"

# First match wins. Same idea as docs/re-deep/rpf-tuning-catalog-1.0.2.1.json,
# with this portal's domain slugs. core-tuning is the leftover bucket.
OUTPUT_DOMAINS = (
    "wanted-law",
    "vehicles-handling",
    "weapons-combat",
    "peds-ai",
    "world-weather",
    "ui-shops",
    "core-tuning",
)

DOMAIN_META = {
    "wanted-law": (
        "Wanted and law",
        "Wanted, dispatch, crime, police, and witness structs decoded as structural metadata.",
    ),
    "vehicles-handling": (
        "Vehicles and handling",
        "Vehicle handling, variation, and garage structs decoded as structural metadata.",
    ),
    "weapons-combat": (
        "Weapons and combat",
        "Weapon, ammo, damage, and combat structs decoded as structural metadata.",
    ),
    "peds-ai": (
        "Peds and AI",
        "Ped, population, scenario, and AI structs decoded as structural metadata.",
    ),
    "world-weather": (
        "World and weather",
        "Weather, water, zone, and world structs decoded as structural metadata.",
    ),
    "ui-shops": (
        "UI and shops",
        "Shop, phone, wardrobe, HUD, and UI structs decoded as structural metadata.",
    ),
    "core-tuning": (
        "Core tuning",
        "Structs that do not match a more specific tuning domain.",
    ),
}

MEMBER_HASH_IGNORE_BELOW = 0x1000
MAX_INPUT_BYTES = 64 * 1024 * 1024

_IDENT_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,63}$")
_XPATH_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]*(?:/[A-Za-z_][A-Za-z0-9_]*)*$")
_VFS_RE = re.compile(
    r"^(common|platform|commoncrc):/[A-Za-z0-9._~+-]+(?:/[A-Za-z0-9._~+-]+)*$"
)
_HASH_TOKEN_RE = re.compile(r"^0x[0-9A-Fa-f]{1,16}$")
_NUMERIC_RE = re.compile(r"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:[eE][+-]?\d+)?$")
_SLUG_EDGE_RE = re.compile(r"^-+|-+$")
_PLACEHOLDER_SEGMENTS = frozenset({
    "todo", "unknown", "null", "none", "placeholder", "fixme", "tbd", "temp",
})
_STRIP_KEYS = frozenset({
    "text", "raw", "raw_text", "value_text", "dialogue", "dialog", "subtitle",
    "caption", "xml", "xml_body", "inner_xml", "inner_text", "content",
    "string_value", "sample", "example_text", "speech", "quote", "localized",
    "display_name", "label", "comment", "comments", "body", "summary",
    "description", "line", "value", "string", "title_text",
})
_FORMATS = frozenset({"xml", "ymt_pso", "meta"})

# Runtime type byte -> (dataset type, short detail). From psin-lsch-lenm-1.0.2.1.
RUNTIME_TYPES = {
    0x01: ("bool", "u8"),
    0x05: ("struct", "struct"),
    0x07: ("struct", "struct"),
    0x13: ("int", "u16"),
    0x14: ("int", "i32"),
    0x15: ("int", "u32"),
    0x21: ("float", "f32"),
    0x31: ("array", "vec4"),
    0x42: ("string", "string"),
    0x4A: ("string", "hash"),
    0x52: ("array", "array"),
    0x5C: ("array", "pointer-array"),
    0x62: ("enum", "enum"),
    0x65: ("bitset", "bitset"),
    0x71: ("struct", "map"),
}

TYPE_ALIASES = {
    "float": "float", "f32": "float", "single": "float", "double": "float", "f64": "float",
    "int": "int", "i32": "int", "u32": "int", "s32": "int", "int32": "int", "uint": "int",
    "uint32": "int", "u16": "int", "i16": "int", "u8": "int", "i8": "int", "byte": "int",
    "sbyte": "int", "long": "int", "bool": "bool", "boolean": "bool",
    "string": "string", "hash": "string", "text": "string",
    "bitset": "bitset", "flags": "bitset", "bitflags": "bitset",
    "enum": "enum",
    "struct": "struct", "object": "struct", "map": "struct",
    "array": "array", "list": "array", "vec4": "array", "vector": "array",
}


class ExtractError(Exception):
    """The extract could not be turned into a valid dataset."""


def joaat32(name: str) -> int:
    """Case-insensitive ASCII Jenkins one-at-a-time, matching ``0x04FC21D0``."""
    hashed = 0
    for byte in name.encode("utf-8"):
        if 65 <= byte <= 90:
            byte += 32
        hashed = (hashed + byte) & 0xFFFFFFFF
        hashed = (hashed + (hashed << 10)) & 0xFFFFFFFF
        hashed ^= hashed >> 6
    hashed = (hashed + (hashed << 3)) & 0xFFFFFFFF
    hashed ^= hashed >> 11
    return (hashed + (hashed << 15)) & 0xFFFFFFFF


def format_hash(value: int) -> str:
    return f"0x{value & 0xFFFFFFFF:08X}"


def format_mask(value: int) -> str:
    masked = value & 0xFFFFFFFFFFFFFFFF
    if masked <= 0xFFFFFFFF:
        return f"0x{masked:08X}"
    return f"0x{masked:X}"


def format_offset(value: int) -> str:
    return f"0x{value:X}"


def _is_bool(value: object) -> bool:
    return isinstance(value, bool)


def parse_u64(value: object) -> Optional[int]:
    if _is_bool(value) or value is None:
        return None
    if isinstance(value, int):
        return value & 0xFFFFFFFFFFFFFFFF
    if isinstance(value, float):
        if value != value or value in (float("inf"), float("-inf")) or not value.is_integer():
            return None
        return int(value) & 0xFFFFFFFFFFFFFFFF
    if not isinstance(value, str):
        return None
    text = value.strip().lower()
    if not text:
        return None
    if text.startswith("0x"):
        body = text[2:]
        if not body or len(body) > 16 or any(ch not in "0123456789abcdef" for ch in body):
            return None
        return int(body, 16)
    if text.startswith("-") and text[1:].isdigit():
        return int(text, 10) & 0xFFFFFFFFFFFFFFFF
    if text.isdigit():
        return int(text, 10) & 0xFFFFFFFFFFFFFFFF
    if len(text) == 8 and all(ch in "0123456789abcdef" for ch in text):
        return int(text, 16)
    return None


def parse_hash(value: object) -> Optional[int]:
    parsed = parse_u64(value)
    if parsed is None:
        return None
    return parsed & 0xFFFFFFFF


def parse_int(value: object) -> Optional[int]:
    """Signed integer. Hex strings stay non-negative. Bool is not an int."""
    if _is_bool(value) or value is None:
        return None
    if isinstance(value, int):
        return value
    if isinstance(value, float):
        if value != value or value in (float("inf"), float("-inf")) or not value.is_integer():
            return None
        return int(value)
    if not isinstance(value, str):
        return None
    text = value.strip()
    if text.lower().startswith("0x"):
        return parse_u64(text)
    if (text.startswith("-") and text[1:].isdigit()) or text.isdigit():
        try:
            return int(text, 10)
        except ValueError:
            return None
    return None


def is_identifier(value: object) -> bool:
    return isinstance(value, str) and _IDENT_RE.fullmatch(value) is not None


def is_numeric_hint(value: str) -> bool:
    return _NUMERIC_RE.fullmatch(value.strip()) is not None


def is_verified_vfs_path(value: object) -> bool:
    """True for a real RAGE virtual path that can be a patch target."""
    if not isinstance(value, str):
        return False
    text = value.strip()
    if not text or len(text) > 240 or "://" in text:
        return False
    if _VFS_RE.fullmatch(text) is None:
        return False
    segments = text.split(":/", 1)[1].split("/")
    if any(segment in {".", ".."} or segment.lower() in _PLACEHOLDER_SEGMENTS for segment in segments):
        return False
    return True


def entry_kind_for_path(vfs_path: str) -> str:
    if is_verified_vfs_path(vfs_path):
        return ENTRY_KIND_FILE
    return ENTRY_KIND_PSIN


def _tokens(text: str) -> set[str]:
    return {tok for tok in re.split(r"[^a-z0-9]+", text.lower()) if tok}


def _has_ai_segment(text: str) -> bool:
    padded = "/" + text.lower().replace("\\", "/") + "/"
    return "/ai/" in padded


def classify_domain(*parts: str) -> str:
    """Classify a struct from its resolved name, fields, and VFS path."""
    text = " ".join(part for part in parts if part)
    lower = text.lower()
    tokens = _tokens(lower)

    def has_sub(*words: str) -> bool:
        return any(word in lower for word in words)

    def has_token(*words: str) -> bool:
        return any(word in tokens for word in words)

    def has_ped() -> bool:
        return any(tok == "ped" or tok.startswith("ped") for tok in tokens)

    if has_sub("weapon", "loadout", "explosion", "combat", "damage", "ammo"):
        return "weapons-combat"
    if has_sub("witness", "dispatch", "crime", "police", "wanted") or has_token("law", "laws"):
        return "wanted-law"
    if has_sub(
        "handling", "vehicle", "carvariation", "carcol", "carmod", "vehmod", "modkit",
    ) or has_token("mods", "garage", "garages"):
        return "vehicles-handling"
    if has_sub("relationship", "population", "scenario") or _has_ai_segment(lower) or has_ped():
        return "peds-ai"
    if has_sub("weather", "timecycle", "popcycle", "heightmap") or has_token(
        "water", "zone", "zones", "grass", "fence",
    ):
        return "world-weather"
    if has_sub(
        "phone", "shop", "wardrobe", "pause", "minimap", "blip", "commerce", "gps", "prompt",
    ) or has_token("hud", "ui", "map", "feed", "feeds"):
        return "ui-shops"
    return "core-tuning"


def slugify(text: str) -> str:
    chars: list[str] = []
    prev_dash = False
    for ch in text.lower():
        if ("a" <= ch <= "z") or ("0" <= ch <= "9"):
            chars.append(ch)
            prev_dash = False
        elif chars and not prev_dash:
            chars.append("-")
            prev_dash = True
    slug = _SLUG_EDGE_RE.sub("", "".join(chars))
    return slug or "entry"


def slug_vfs(vfs_path: str) -> str:
    rest = vfs_path.split(":/", 1)[1]
    for ext in (".meta", ".xml", ".ymt", ".pso", ".dat"):
        if rest.lower().endswith(ext):
            rest = rest[: -len(ext)]
            break
    return slugify(rest)


def unresolved_name(hash_value: int) -> str:
    return f"UNRESOLVED_{hash_value & 0xFFFFFFFF:08X}"


def _configure_stdio() -> None:
    for stream in (sys.stdout, sys.stderr):
        reconfigure = getattr(stream, "reconfigure", None)
        if reconfigure is None:
            continue
        try:
            reconfigure(encoding="utf-8", errors="replace")
        except (OSError, ValueError):
            pass


def load_json(path: Path) -> Any:
    if not path.is_file():
        raise ExtractError(f"input not found: {path}")
    size = path.stat().st_size
    if size > MAX_INPUT_BYTES:
        raise ExtractError(f"input is larger than {MAX_INPUT_BYTES} bytes: {path}")
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except json.JSONDecodeError as exc:
        raise ExtractError(f"invalid JSON in {path}: {exc.msg}") from exc
    except UnicodeError as exc:
        raise ExtractError(f"input is not UTF-8: {path}") from exc


def _as_dict(value: object) -> Optional[dict[str, Any]]:
    if isinstance(value, dict):
        return value
    return None


def _as_list(value: object) -> list[Any]:
    if isinstance(value, list):
        return value
    return []


def _pick(obj: dict[str, Any], *keys: str) -> Any:
    for key in keys:
        if key in obj:
            return obj[key]
    return None


def _should_forbid(text: str, key: Optional[str]) -> bool:
    if len(text) < 8 or is_verified_vfs_path(text):
        return False
    if _HASH_TOKEN_RE.fullmatch(text) or is_numeric_hint(text):
        return False
    if ":/" in text or "://" in text:
        return True
    stripped_key = key or ""
    if stripped_key in _STRIP_KEYS:
        return not is_identifier(text)
    if is_identifier(text):
        return False
    if any(ch.isspace() for ch in text):
        return True
    if "<" in text and ">" in text:
        return True
    if len(text) >= 32:
        hexish = sum(ch in "0123456789abcdefABCDEF \n\r\t" for ch in text)
        if hexish / len(text) > 0.95:
            return True
    return False


def _collect_forbidden(node: object, forbidden: set[str], key: Optional[str] = None) -> None:
    if isinstance(node, dict):
        for child_key, child in node.items():
            child_name = str(child_key)
            _collect_forbidden(child, forbidden, child_name)
    elif isinstance(node, list):
        for child in node:
            _collect_forbidden(child, forbidden, key)
    elif isinstance(node, str):
        stripped = node.strip()
        if _should_forbid(stripped, key):
            forbidden.add(stripped)


def _assert_copyright_safe(payload: str, forbidden: set[str]) -> None:
    leaked = [item for item in forbidden if item and item in payload]
    if leaked:
        raise ExtractError(f"refusing to write {len(leaked)} raw text value(s)")


class NameDict:
    """JOAAT32 hash to identifier. Explicit pairs beat names hashed here."""

    def __init__(self) -> None:
        self.computed: dict[int, str] = {}
        self.explicit: dict[int, str] = {}

    def add_name(self, name: object) -> None:
        if not is_identifier(name):
            return
        assert isinstance(name, str)
        hashed = joaat32(name)
        current = self.computed.get(hashed)
        if current is None or name < current:
            self.computed[hashed] = name

    def add_explicit(self, hash_value: object, name: object) -> None:
        if not is_identifier(name):
            return
        parsed = parse_hash(hash_value)
        if parsed is None:
            return
        assert isinstance(name, str)
        current = self.explicit.get(parsed)
        if current is None or name < current:
            self.explicit[parsed] = name

    def resolve(self, hash_value: Optional[int]) -> Optional[str]:
        if hash_value is None:
            return None
        hashed = hash_value & 0xFFFFFFFF
        found = self.explicit.get(hashed)
        if found is not None:
            return found
        return self.computed.get(hashed)


def load_name_dict(doc: object) -> NameDict:
    names = NameDict()
    if doc is None:
        return names
    if isinstance(doc, list):
        _ingest_name_list(names, doc)
        return names
    obj = _as_dict(doc)
    if obj is None:
        raise ExtractError("JOAAT dictionary must be an object or a list")
    if "names" in obj:
        _ingest_name_list(names, obj.get("names"))
    if "entries" in obj:
        _ingest_name_entries(names, obj.get("entries"))
    if "hashes" in obj:
        _ingest_name_entries(names, obj.get("hashes"))
    reserved = {"names", "entries", "hashes", "schema"}
    flat = {key: value for key, value in obj.items() if key not in reserved}
    if flat and not any(key in obj for key in ("names", "entries", "hashes")):
        _ingest_name_entries(names, flat)
    elif flat and all(parse_hash(key) is not None for key in flat):
        _ingest_name_entries(names, flat)
    return names


def _ingest_name_list(names: NameDict, node: object) -> None:
    if isinstance(node, dict):
        _ingest_name_entries(names, node)
        return
    for item in _as_list(node):
        if isinstance(item, str):
            names.add_name(item)
        else:
            _ingest_name_entries(names, item)


def _ingest_name_entries(names: NameDict, node: object) -> None:
    if isinstance(node, dict):
        for key, value in node.items():
            if isinstance(value, str):
                names.add_explicit(key, value)
            elif isinstance(value, dict):
                names.add_explicit(
                    _pick(value, "hash", "name_hash", "vi_hash"),
                    _pick(value, "name", "string"),
                )
        return
    for item in _as_list(node):
        obj = _as_dict(item)
        if obj is None:
            if isinstance(item, str):
                names.add_name(item)
            continue
        names.add_explicit(
            _pick(obj, "hash", "name_hash", "vi_hash"),
            _pick(obj, "name", "string"),
        )


class VfsMap:
    def __init__(self) -> None:
        self.by_hash: dict[int, str] = {}
        self.by_blob: dict[str, str] = {}
        self.by_name: dict[str, str] = {}

    def add_hash(self, hash_value: object, path: object) -> None:
        parsed = parse_hash(hash_value)
        cleaned = _clean_mapped_path(path)
        if parsed is None or cleaned is None:
            return
        self.by_hash.setdefault(parsed, cleaned)

    def add_blob(self, blob_id: object, path: object) -> None:
        cleaned = _clean_mapped_path(path)
        if not isinstance(blob_id, str) or cleaned is None:
            return
        self.by_blob.setdefault(blob_id.strip(), cleaned)

    def add_name(self, name: object, path: object) -> None:
        cleaned = _clean_mapped_path(path)
        if not is_identifier(name) or cleaned is None:
            return
        assert isinstance(name, str)
        self.by_name.setdefault(name, cleaned)


def _clean_mapped_path(value: object) -> Optional[str]:
    if isinstance(value, dict):
        value = _pick(value, "vfs_path", "path", "target")
    if not isinstance(value, str):
        return None
    text = value.strip()
    if is_verified_vfs_path(text):
        return text
    return None


def load_vfs_map(doc: object) -> VfsMap:
    mapping = VfsMap()
    obj = _as_dict(doc)
    if doc is None:
        return mapping
    if obj is None:
        raise ExtractError("VFS map must be an object")
    for key, adder in (
        ("by_struct_hash", mapping.add_hash),
        ("by_hash", mapping.add_hash),
        ("by_blob", mapping.add_blob),
        ("by_blob_id", mapping.add_blob),
        ("by_name", mapping.add_name),
    ):
        if key in obj:
            _ingest_vfs_bucket(obj.get(key), adder)
    paths = obj.get("paths")
    if isinstance(paths, dict):
        _ingest_vfs_flat(mapping, paths)
    reserved = {
        "by_struct_hash", "by_hash", "by_blob", "by_blob_id", "by_name", "paths", "schema",
    }
    flat = {key: value for key, value in obj.items() if key not in reserved}
    if flat:
        _ingest_vfs_flat(mapping, flat)
    return mapping


def _ingest_vfs_bucket(node: object, adder: Any) -> None:
    if isinstance(node, dict):
        for key, value in node.items():
            adder(key, value)
        return
    for item in _as_list(node):
        obj = _as_dict(item)
        if obj is None:
            continue
        adder(_pick(obj, "hash", "id", "blob", "name", "struct"), _pick(obj, "vfs_path", "path"))


def _ingest_vfs_flat(mapping: VfsMap, node: dict[str, Any]) -> None:
    for key, value in node.items():
        if parse_hash(key) is not None and (
            isinstance(key, str) and (key.lower().startswith("0x") or key.isdigit() or len(key) == 8)
        ):
            mapping.add_hash(key, value)
        elif isinstance(key, str) and ("+" in key or key.endswith(".rpf")):
            mapping.add_blob(key, value)
        else:
            mapping.add_name(key, value)
            mapping.add_blob(key, value)


def interpret_type(raw: object) -> Optional[tuple[str, str]]:
    if isinstance(raw, str):
        alias = raw.strip().lower()
        mapped = TYPE_ALIASES.get(alias)
        if mapped is not None:
            return mapped, alias
    if _is_bool(raw):
        return None
    number = raw if isinstance(raw, int) else parse_hash(raw)
    if isinstance(number, int) and not _is_bool(number) and (number & 0xFFFFFFFF) in RUNTIME_TYPES:
        return RUNTIME_TYPES[number & 0xFFFFFFFF]
    return None


@dataclass
class BitRec:
    bit: int
    mask: int
    hash: Optional[int]
    name: str
    resolved: bool


@dataclass
class FieldRec:
    hash: Optional[int]
    name: str
    resolved: bool
    type_name: str
    detail: str
    attr: str
    offset: Optional[int]
    default_hint: Optional[str] = None
    range_hint: Optional[str] = None
    bits: list[BitRec] = field(default_factory=list)
    enum_value: Optional[int] = None
    extra_hash: Optional[int] = None
    conflict: bool = False


@dataclass
class StructRec:
    kind: str
    hash: Optional[int]
    name: str
    resolved: bool
    byte_size: Optional[int]
    xpath_root: str
    fields: list[FieldRec]
    blob_ids: list[str]
    rpf_sources: list[str]
    vfs_paths: list[str]
    origins: set[str]
    format_hints: set[str]
    vi_type: Optional[str] = None
    domain: str = ""


def _resolve_label(
    names: NameDict,
    hash_value: Optional[int],
    explicit: object,
) -> Optional[tuple[str, bool, Optional[int]]]:
    """Pick an identifier for a hash. Low member hashes are filtered by the caller."""
    found = names.resolve(hash_value)
    if found is not None:
        return found, True, hash_value
    if is_identifier(explicit):
        assert isinstance(explicit, str)
        if explicit.startswith("UNRESOLVED_") or explicit.startswith("SLOT_"):
            if hash_value is None:
                return None
            return unresolved_name(hash_value), False, hash_value
        return explicit, True, hash_value
    if hash_value is None:
        return None
    return unresolved_name(hash_value), False, hash_value


def _clean_attr(value: object) -> str:
    if is_identifier(value):
        assert isinstance(value, str)
        return value
    return ""


def _clean_xpath(value: object) -> str:
    if not isinstance(value, str):
        return ""
    text = value.strip()
    if _XPATH_RE.fullmatch(text):
        return text
    return ""


def _numeric_hint(value: object) -> Optional[str]:
    if _is_bool(value):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if value != value or value in (float("inf"), float("-inf")):
            return None
        return format(value, ".12g")
    if isinstance(value, str) and is_numeric_hint(value):
        return value.strip()
    return None


def _range_hint(obj: dict[str, Any]) -> Optional[str]:
    low = _numeric_hint(_pick(obj, "min", "minimum"))
    high = _numeric_hint(_pick(obj, "max", "maximum"))
    if low is None or high is None:
        return None
    return f"[{low}, {high}]"


def _default_hint(obj: dict[str, Any]) -> Optional[str]:
    for key in ("default", "default_hint", "numeric_default", "value"):
        if key not in obj:
            continue
        raw = obj.get(key)
        if key == "value" and (_is_bool(raw) or isinstance(raw, str) and not is_numeric_hint(raw)):
            continue
        hint = _numeric_hint(raw)
        if hint is None or (key == "value" and hint in {"true", "false"}):
            continue
        return hint
    return None


def _better_label(current: tuple[str, bool], incoming: tuple[str, bool]) -> tuple[str, bool]:
    if current[1] != incoming[1]:
        return current if current[1] else incoming
    rank_current = (current[0].startswith("UNRESOLVED_"), current[0].startswith("SLOT_"), len(current[0]), current[0])
    rank_incoming = (incoming[0].startswith("UNRESOLVED_"), incoming[0].startswith("SLOT_"), len(incoming[0]), incoming[0])
    return current if rank_current <= rank_incoming else incoming


def _parse_bits(node: object, names: NameDict) -> list[BitRec]:
    bits: list[BitRec] = []
    for item in _as_list(node):
        obj = _as_dict(item)
        if obj is None:
            continue
        bit_index = parse_int(_pick(obj, "bit", "index"))
        mask = parse_u64(_pick(obj, "mask", "bits"))
        if bit_index is None and mask is not None and mask > 0:
            bit_index = (mask & -mask).bit_length() - 1
        if bit_index is None or bit_index < 0 or bit_index > 63:
            continue
        if mask is None or mask <= 0:
            mask = 1 << bit_index
        label = _resolve_label(names, parse_hash(_pick(obj, "hash", "name_hash")), _pick(obj, "name"))
        if label is None:
            continue
        name, resolved, hashed = label
        bits.append(BitRec(bit=bit_index, mask=mask, hash=hashed, name=name, resolved=resolved))
    return bits


def _merge_bits(current: list[BitRec], incoming: list[BitRec]) -> list[BitRec]:
    by_bit: dict[int, BitRec] = {bit.bit: bit for bit in current}
    for bit in incoming:
        existing = by_bit.get(bit.bit)
        if existing is None:
            by_bit[bit.bit] = bit
            continue
        name, resolved = _better_label((existing.name, existing.resolved), (bit.name, bit.resolved))
        existing.name = name
        existing.resolved = resolved
        if existing.hash is None:
            existing.hash = bit.hash
        if bit.mask and existing.mask != bit.mask:
            existing.mask = min(existing.mask, bit.mask)
    return [by_bit[key] for key in sorted(by_bit)]


def _field_key(item: FieldRec) -> tuple[Any, ...]:
    if item.enum_value is not None:
        return ("v", item.enum_value)
    if item.hash is not None:
        return ("h", item.hash)
    return ("n", item.name.casefold())


def _merge_field(current: FieldRec, incoming: FieldRec) -> None:
    name, resolved = _better_label((current.name, current.resolved), (incoming.name, incoming.resolved))
    current.name = name
    current.resolved = resolved
    if current.hash is None:
        current.hash = incoming.hash
    if current.type_name != incoming.type_name:
        current.conflict = True
        if incoming.type_name < current.type_name:
            current.type_name = incoming.type_name
            current.detail = incoming.detail
    if current.offset is None:
        current.offset = incoming.offset
    elif incoming.offset is not None and incoming.offset != current.offset:
        current.conflict = True
        current.offset = min(current.offset, incoming.offset)
    if not current.attr and incoming.attr:
        current.attr = incoming.attr
    if current.default_hint is None:
        current.default_hint = incoming.default_hint
    if current.range_hint is None:
        current.range_hint = incoming.range_hint
    if current.extra_hash is None:
        current.extra_hash = incoming.extra_hash
    elif incoming.extra_hash is not None and incoming.extra_hash != current.extra_hash:
        current.conflict = True
        current.extra_hash = min(current.extra_hash, incoming.extra_hash)
    if current.enum_value is None:
        current.enum_value = incoming.enum_value
    current.bits = _merge_bits(current.bits, incoming.bits)
    current.conflict = current.conflict or incoming.conflict


def _new_field(
    names: NameDict,
    obj: dict[str, Any],
    *,
    enum_value: Optional[int] = None,
    ignore_low_hash: bool,
) -> Optional[FieldRec]:
    hashed = parse_hash(_pick(obj, "hash", "name_hash", "member_hash", "vi_hash"))
    if ignore_low_hash and hashed is not None and hashed < MEMBER_HASH_IGNORE_BELOW:
        return None
    label = _resolve_label(names, hashed, _pick(obj, "name"))
    if label is None:
        return None
    name, resolved, hashed = label
    typed = interpret_type(_pick(obj, "type", "field_type"))
    if typed is None:
        typed = interpret_type(_pick(obj, "runtime_type", "runtime", "type_id"))
    bits = _parse_bits(_pick(obj, "bits", "flags", "bitset"), names)
    if typed is None and bits:
        typed = ("bitset", "bitset")
    if typed is None and enum_value is not None:
        typed = ("enum", "enum")
    if typed is None:
        return None
    type_name, detail = typed
    offset = parse_int(_pick(obj, "offset", "byte_offset"))
    if offset is not None and offset < 0:
        offset = None
    extra = parse_hash(_pick(obj, "extra", "enum_hash", "struct_hash", "referenced_hash"))
    if extra == hashed:
        extra = parse_hash(_pick(obj, "extra", "referenced_hash"))
    return FieldRec(
        hash=hashed,
        name=name,
        resolved=resolved,
        type_name=type_name,
        detail=detail,
        attr=_clean_attr(_pick(obj, "attr", "attribute")),
        offset=offset,
        default_hint=_default_hint(obj),
        range_hint=_range_hint(obj),
        bits=bits,
        enum_value=enum_value,
        extra_hash=extra,
    )


def _parse_enum_values(node: object, names: NameDict) -> list[FieldRec]:
    fields: list[FieldRec] = []
    for item in _as_list(node):
        obj = _as_dict(item)
        if obj is None:
            continue
        value = parse_int(_pick(obj, "value", "int", "i64", "enum_value"))
        if value is None:
            continue
        field_rec = _new_field(names, obj, enum_value=value, ignore_low_hash=False)
        if field_rec is None:
            continue
        field_rec.enum_value = value
        field_rec.type_name = "enum"
        field_rec.detail = "enum"
        if field_rec.default_hint is None:
            field_rec.default_hint = str(value)
        fields.append(field_rec)
    return fields


def _dedupe_fields(fields: list[FieldRec]) -> list[FieldRec]:
    merged: dict[tuple[Any, ...], FieldRec] = {}
    order: list[tuple[Any, ...]] = []
    for item in fields:
        key = _field_key(item)
        current = merged.get(key)
        if current is None:
            merged[key] = item
            order.append(key)
            continue
        _merge_field(current, item)
    return [merged[key] for key in order]


def _safe_token(value: object) -> str:
    if not isinstance(value, str):
        return ""
    text = value.strip()
    if re.fullmatch(r"[A-Za-z0-9_.:@+-]+", text) and len(text) <= 80:
        return text
    return ""


def _blob_id(rpf: str, offset: Optional[int], explicit: object, index: int) -> str:
    if isinstance(explicit, str) and _safe_token(explicit):
        return explicit.strip()
    if rpf and offset is not None:
        return f"{rpf}+{format_offset(offset)}"
    if rpf:
        return f"{rpf}#{index}"
    return f"blob-{index}"


def _parse_struct_object(
    obj: dict[str, Any],
    names: NameDict,
    *,
    kind: str,
    blob_id: str,
    rpf: str,
    vfs_path: str,
    origin: str,
    format_hint: Optional[str],
    xpath_root: str,
) -> Optional[StructRec]:
    hashed = parse_hash(_pick(obj, "hash", "name_hash", "struct_hash", "vi_hash", "enum_hash"))
    label = _resolve_label(names, hashed, _pick(obj, "name"))
    if label is None:
        return None
    name, resolved, hashed = label
    if kind == "enum":
        fields = _parse_enum_values(_pick(obj, "values", "entries", "enums"), names)
    else:
        fields = []
        for member in _as_list(_pick(obj, "members", "fields", "schema")):
            member_obj = _as_dict(member)
            if member_obj is None:
                continue
            parsed = _new_field(names, member_obj, ignore_low_hash=origin == "psin")
            if parsed is not None:
                fields.append(parsed)
    fields = _dedupe_fields(fields)
    if not fields:
        return None
    byte_size = parse_int(_pick(obj, "byte_size", "size", "bytes"))
    if byte_size is not None and byte_size < 0:
        byte_size = None
    vi_type = _pick(obj, "vi_type", "par_type")
    if kind == "enum":
        stored_type: Optional[str] = "parEnum"
    elif is_identifier(vi_type):
        assert isinstance(vi_type, str)
        stored_type = vi_type
    else:
        stored_type = None
    hints = {format_hint} if format_hint in _FORMATS else set()
    own_xpath = _clean_xpath(_pick(obj, "xpath_root", "xpath", "root"))
    return StructRec(
        kind=kind,
        hash=hashed,
        name=name,
        resolved=resolved,
        byte_size=byte_size,
        xpath_root=own_xpath or xpath_root,
        fields=fields,
        blob_ids=[blob_id] if blob_id else [],
        rpf_sources=[rpf] if rpf else [],
        vfs_paths=[vfs_path] if vfs_path else [],
        origins={origin},
        format_hints=set(hints),
        vi_type=stored_type,
    )


def _format_hint_from_path(vfs_path: str, explicit: object) -> Optional[str]:
    lower = vfs_path.lower()
    if lower.endswith(".xml"):
        return "xml"
    if lower.endswith(".meta") or lower.endswith(".dat"):
        return "meta"
    if lower.endswith(".ymt") or lower.endswith(".pso"):
        return "ymt_pso"
    if isinstance(explicit, str) and explicit.strip().lower() in _FORMATS:
        return explicit.strip().lower()
    return None


def parse_xml_document(doc: object, names: NameDict) -> list[StructRec]:
    if doc is None:
        return []
    files: list[Any]
    if isinstance(doc, list):
        files = doc
    else:
        obj = _as_dict(doc)
        if obj is None:
            raise ExtractError("XML schema summary must be an object or a list")
        files = _as_list(_pick(obj, "files", "documents", "schemas"))
        if not files and ("structs" in obj or "fields" in obj):
            files = [obj]
    records: list[StructRec] = []
    for file_obj in files:
        parsed = _as_dict(file_obj)
        if parsed is None:
            continue
        raw_path = _pick(parsed, "vfs_path", "path")
        vfs_path = raw_path.strip() if isinstance(raw_path, str) and is_verified_vfs_path(raw_path.strip()) else ""
        hint = _format_hint_from_path(vfs_path, _pick(parsed, "format"))
        if hint is None and vfs_path == "" and isinstance(_pick(parsed, "format"), str):
            explicit = str(_pick(parsed, "format")).strip().lower()
            hint = explicit if explicit in _FORMATS else "xml"
        if hint is None:
            hint = "xml" if vfs_path == "" or not vfs_path.lower().endswith(".dat") else "meta"
        structs = _as_list(_pick(parsed, "structs", "schema"))
        if not structs and "fields" in parsed:
            structs = [parsed]
        root = _clean_xpath(_pick(parsed, "root", "xpath_root"))
        for struct in structs:
            struct_obj = _as_dict(struct)
            if struct_obj is None:
                continue
            record = _parse_struct_object(
                struct_obj,
                names,
                kind="struct",
                blob_id="",
                rpf="",
                vfs_path=vfs_path,
                origin="xml",
                format_hint=hint,
                xpath_root=root,
            )
            if record is not None:
                records.append(record)
    return records


def parse_psin_document(doc: object, names: NameDict) -> list[StructRec]:
    if doc is None:
        return []
    blobs: list[Any]
    if isinstance(doc, list):
        blobs = doc
    else:
        obj = _as_dict(doc)
        if obj is None:
            raise ExtractError("PSIN schema summary must be an object or a list")
        blobs = _as_list(_pick(obj, "blobs", "files", "schemas"))
        if not blobs and any(key in obj for key in ("structs", "enums", "lenm", "lsch")):
            blobs = [obj]
    records: list[StructRec] = []
    for index, blob in enumerate(blobs):
        blob_obj = _as_dict(blob)
        if blob_obj is None:
            continue
        rpf = _safe_token(_pick(blob_obj, "rpf", "archive", "rpf_source"))
        offset = parse_int(_pick(blob_obj, "offset", "file_offset"))
        blob_id = _blob_id(rpf, offset, _pick(blob_obj, "id", "blob_id"), index)
        for struct in _as_list(_pick(blob_obj, "structs", "lsch", "structures")):
            struct_obj = _as_dict(struct)
            if struct_obj is None:
                continue
            record = _parse_struct_object(
                struct_obj,
                names,
                kind="struct",
                blob_id=blob_id,
                rpf=rpf,
                vfs_path="",
                origin="psin",
                format_hint="ymt_pso",
                xpath_root="",
            )
            if record is not None:
                records.append(record)
        enum_nodes = _as_list(_pick(blob_obj, "enums", "lenm"))
        for enum_obj in enum_nodes:
            parsed = _as_dict(enum_obj)
            if parsed is None:
                continue
            record = _parse_struct_object(
                parsed,
                names,
                kind="enum",
                blob_id=blob_id,
                rpf=rpf,
                vfs_path="",
                origin="psin",
                format_hint="ymt_pso",
                xpath_root="",
            )
            if record is not None:
                records.append(record)
    return records


def _merge_key(record: StructRec) -> tuple[Any, ...]:
    if record.hash is not None:
        return (record.kind, "hash", record.hash)
    return (record.kind, "name", record.name.casefold(), tuple(record.vfs_paths), tuple(record.blob_ids))


def _merge_struct(current: StructRec, incoming: StructRec) -> None:
    name, resolved = _better_label((current.name, current.resolved), (incoming.name, incoming.resolved))
    current.name = name
    current.resolved = resolved
    if current.hash is None:
        current.hash = incoming.hash
    if incoming.byte_size is not None:
        current.byte_size = incoming.byte_size if current.byte_size is None else max(current.byte_size, incoming.byte_size)
    if not current.xpath_root:
        current.xpath_root = incoming.xpath_root
    elif incoming.xpath_root and incoming.xpath_root < current.xpath_root:
        current.xpath_root = incoming.xpath_root
    if current.vi_type is None:
        current.vi_type = incoming.vi_type
    for blob_id in incoming.blob_ids:
        if blob_id not in current.blob_ids:
            current.blob_ids.append(blob_id)
    for rpf in incoming.rpf_sources:
        if rpf not in current.rpf_sources:
            current.rpf_sources.append(rpf)
    for path in incoming.vfs_paths:
        if path not in current.vfs_paths:
            current.vfs_paths.append(path)
    current.origins |= incoming.origins
    current.format_hints |= incoming.format_hints
    current.fields = _dedupe_fields(current.fields + incoming.fields)


def merge_structs(records: Iterable[StructRec]) -> list[StructRec]:
    ordered = sorted(records, key=lambda rec: (
        rec.kind,
        rec.hash if rec.hash is not None else -1,
        rec.name.casefold(),
        rec.vfs_paths[0] if rec.vfs_paths else "",
        rec.blob_ids[0] if rec.blob_ids else "",
    ))
    merged: dict[tuple[Any, ...], StructRec] = {}
    order: list[tuple[Any, ...]] = []
    for record in ordered:
        key = _merge_key(record)
        current = merged.get(key)
        if current is None:
            merged[key] = record
            order.append(key)
            continue
        _merge_struct(current, record)
    return [merged[key] for key in order]


def _blob_sort_key(blob_id: str) -> tuple[Any, ...]:
    if "+" in blob_id:
        rpf, _, offset = blob_id.partition("+")
        parsed = parse_int(offset)
        if parsed is not None:
            return (rpf, parsed, blob_id)
    return (blob_id, 0, blob_id)


def _assign_paths(record: StructRec, vfs_map: VfsMap) -> None:
    found: list[str] = []
    for blob_id in record.blob_ids:
        path = vfs_map.by_blob.get(blob_id)
        if path and path not in found:
            found.append(path)
    if record.hash is not None:
        path = vfs_map.by_hash.get(record.hash)
        if path and path not in found:
            found.append(path)
    if record.resolved:
        path = vfs_map.by_name.get(record.name)
        if path and path not in found:
            found.append(path)
    for path in record.vfs_paths:
        if is_verified_vfs_path(path) and path not in found:
            found.append(path)
    record.vfs_paths = sorted(path for path in found if is_verified_vfs_path(path))


def _classify_record(record: StructRec) -> None:
    parts = [record.name, *record.vfs_paths]
    for item in record.fields:
        parts.append(item.name)
        for bit in item.bits:
            parts.append(bit.name)
    record.domain = classify_domain(*parts)


def _field_verified(item: FieldRec) -> bool:
    if item.conflict or not item.resolved:
        return False
    if item.name.startswith("UNRESOLVED_") or item.name.startswith("SLOT_"):
        return False
    if item.type_name == "bitset":
        if not item.bits:
            return False
        for bit in item.bits:
            if not bit.resolved or bit.name.startswith("UNRESOLVED_") or bit.name.startswith("SLOT_"):
                return False
    return True


def _sort_fields(record: StructRec) -> None:
    if record.kind == "enum":
        record.fields.sort(key=lambda item: (
            item.enum_value is None,
            item.enum_value if item.enum_value is not None else 0,
            item.name.casefold(),
        ))
        return
    record.fields.sort(key=lambda item: (
        item.offset is None,
        item.offset if item.offset is not None else 0,
        item.name.casefold(),
        item.hash if item.hash is not None else 0,
    ))
    for item in record.fields:
        item.bits.sort(key=lambda bit: (bit.bit, bit.mask, bit.name))


def _unique_name(base: str, hashed: Optional[int], used: set[str]) -> str:
    if base not in used:
        used.add(base)
        return base
    suffix = f"{hashed & 0xFFFFFFFF:08X}" if hashed is not None else "dup"
    candidate = f"{base}_{suffix}"
    number = 2
    while candidate in used:
        candidate = f"{base}_{suffix}_{number}"
        number += 1
    used.add(candidate)
    return candidate


@dataclass
class FileGroup:
    domain: str
    vfs_path: str
    blob_id: str
    structs: list[StructRec]

    def slug(self) -> str:
        if self.vfs_path:
            return slug_vfs(self.vfs_path)
        if self.blob_id:
            return slugify(self.blob_id)
        return slugify(self.structs[0].name if self.structs else "entry")


def _group_records(records: list[StructRec]) -> dict[str, list[FileGroup]]:
    groups: dict[tuple[str, str, str], FileGroup] = {}
    for record in records:
        _sort_fields(record)
        vfs_path = record.vfs_paths[0] if record.vfs_paths else ""
        blob_id = ""
        if not vfs_path and record.blob_ids:
            blob_id = sorted(record.blob_ids, key=_blob_sort_key)[0]
        key = (record.domain, vfs_path, blob_id if not vfs_path else "")
        group = groups.get(key)
        if group is None:
            group = FileGroup(domain=record.domain, vfs_path=vfs_path, blob_id=blob_id, structs=[])
            groups[key] = group
        group.structs.append(record)
    by_domain: dict[str, list[FileGroup]] = {domain: [] for domain in OUTPUT_DOMAINS}
    for group in groups.values():
        group.structs.sort(key=lambda rec: (rec.name.casefold(), rec.hash if rec.hash is not None else 0))
        by_domain.setdefault(group.domain, []).append(group)
    for domain, domain_groups in by_domain.items():
        domain_groups.sort(key=lambda group: (group.slug(), group.vfs_path, group.blob_id))
        by_domain[domain] = domain_groups
    return by_domain


def _describe_field(item: FieldRec) -> str:
    parts: list[str] = []
    if item.enum_value is not None:
        parts.append(f"Value {item.enum_value}.")
    if item.resolved and item.hash is not None:
        parts.append(f"JOAAT32 {format_hash(item.hash)}.")
    elif item.hash is not None:
        parts.append(f"Unresolved name hash {format_hash(item.hash)}.")
    if item.detail:
        parts.append(f"Type {item.detail}.")
    if item.offset is not None:
        parts.append(f"Offset {format_offset(item.offset)}.")
    if item.extra_hash is not None:
        parts.append(f"Referenced hash {format_hash(item.extra_hash)}.")
    if not parts:
        parts.append(f"Structural {item.type_name} field.")
    return " ".join(parts)


def _describe_bit(bit: BitRec) -> str:
    parts = [f"Bit {bit.bit}.", f"Mask {format_mask(bit.mask)}."]
    if bit.resolved and bit.hash is not None:
        parts.append(f"JOAAT32 {format_hash(bit.hash)}.")
    elif bit.hash is not None:
        parts.append(f"Unresolved name hash {format_hash(bit.hash)}.")
    else:
        parts.append("Structural flag.")
    return " ".join(parts)


def _hint_to_json(hint: str) -> Any:
    text = hint.strip()
    if re.fullmatch(r"[+-]?\d+", text):
        return int(text)
    if text in {"true", "false"}:
        return text == "true"
    if is_numeric_hint(text):
        return float(text)
    return "{{value}}"


def _field_xpath(xpath_root: str, field_name: str) -> str:
    if xpath_root and field_name and xpath_root != field_name:
        return f"{xpath_root}/{field_name}"
    return xpath_root or field_name


def _patch_example(item: FieldRec, xpath_root: str, kind: str) -> Optional[dict[str, Any]]:
    if kind != ENTRY_KIND_FILE:
        return None
    xpath = _field_xpath(xpath_root, item.name)
    if not xpath:
        return None
    if item.type_name == "bitset":
        if not item.bits or any(not bit.resolved for bit in item.bits):
            return None
        return {
            "op": "set_bitset",
            "xpath": xpath,
            "bits": [
                {"name": bit.name, "mask": format_mask(bit.mask), "enabled": False}
                for bit in item.bits
            ],
        }
    if item.type_name in {"struct", "array"}:
        return None
    if item.attr:
        value = _hint_to_json(item.default_hint) if item.default_hint else "{{value}}"
        return {"op": "set_attr", "xpath": xpath, "attr": item.attr, "value": value}
    text = item.default_hint if item.default_hint and is_numeric_hint(item.default_hint) else "{{value}}"
    return {"op": "set_text", "xpath": xpath, "text": text}


def _render_field(item: FieldRec, xpath_root: str, kind: str) -> dict[str, Any]:
    rendered: dict[str, Any] = {
        "name": item.name,
        "type": item.type_name,
        "attr": item.attr,
    }
    if item.default_hint and (is_numeric_hint(item.default_hint) or item.default_hint in {"true", "false"}):
        rendered["default_hint"] = item.default_hint
    if item.range_hint:
        rendered["range_hint"] = item.range_hint
    rendered["description"] = _describe_field(item)
    rendered["verified"] = _field_verified(item)
    if item.bits:
        rendered["bits"] = [
            {
                "bit": bit.bit,
                "mask": format_mask(bit.mask),
                "name": bit.name,
                "description": _describe_bit(bit),
            }
            for bit in item.bits
        ]
    patch = _patch_example(item, xpath_root, kind)
    if patch is not None:
        rendered["patch_example"] = patch
    return rendered


def _struct_summary(record: StructRec) -> str:
    tags: list[str] = []
    if record.hash is not None:
        tags.append(f"struct_hash={format_hash(record.hash)}")
    if record.byte_size is not None:
        tags.append(f"byte_size={record.byte_size}")
    if record.kind == "enum":
        sentence = f"Enum table with {len(record.fields)} values."
    else:
        sentence = f"Decoded struct with {len(record.fields)} structural fields."
    if tags:
        return "; ".join(tags) + ". " + sentence
    return sentence


def _render_struct(record: StructRec, kind: str) -> dict[str, Any]:
    used: set[str] = set()
    fields: list[dict[str, Any]] = []
    for item in record.fields:
        item.name = _unique_name(item.name, item.hash, used)
        fields.append(_render_field(item, record.xpath_root, kind))
    return {
        "name": record.name,
        "vi_hash": format_hash(record.hash) if record.hash is not None else None,
        "vi_type": record.vi_type,
        "xpath_root": record.xpath_root,
        "summary": _struct_summary(record),
        "fields": fields,
    }


def _source_notes(group: FileGroup, kind: str) -> str:
    rpfs = sorted({rpf for record in group.structs for rpf in record.rpf_sources})
    hashes = [format_hash(record.hash) for record in group.structs if record.hash is not None]
    sizes = [record.byte_size for record in group.structs if record.hash is not None]
    parts = [f"entry_kind={kind}"]
    if rpfs:
        parts.append("rpf_source=" + ",".join(rpfs))
    if hashes and len(hashes) == len(group.structs):
        parts.append("struct_hash=" + ",".join(hashes))
    if sizes and len(sizes) == len(group.structs) and all(size is not None for size in sizes):
        parts.append("byte_size=" + ",".join(str(size) for size in sizes))
    if group.blob_id and kind == ENTRY_KIND_PSIN:
        parts.append("blob=" + group.blob_id)
    if group.vfs_path:
        parts.append("vfs_path=" + group.vfs_path)
    return "; ".join(parts)


def _file_summary(group: FileGroup, kind: str) -> str:
    if kind == ENTRY_KIND_FILE:
        summary = f"Structural metadata for {group.vfs_path}. Raw text values are omitted."
        if group.vfs_path.lower().endswith(".dat"):
            summary += " The path suffix is .dat; the dataset format records it as meta."
        return summary
    rpfs = sorted({rpf for record in group.structs for rpf in record.rpf_sources})
    source = ", ".join(rpfs) if rpfs else "an RPF blob"
    return (
        f"Decoded PSIN schema from {source}. "
        "No verified VFS path, so this entry is not a patch target."
    )


def _group_format(group: FileGroup) -> str:
    hinted = {hint for record in group.structs for hint in record.format_hints}
    path = group.vfs_path.lower()
    if path.endswith(".xml"):
        return "xml"
    if path.endswith(".meta") or path.endswith(".dat"):
        return "meta"
    for candidate in ("meta", "xml"):
        if candidate in hinted:
            return candidate
    if any("xml" in record.origins and "psin" not in record.origins for record in group.structs):
        return "xml"
    return "meta"


def _file_status(kind: str, structs: list[dict[str, Any]]) -> str:
    flags = [field_doc["verified"] is True for struct in structs for field_doc in struct["fields"]]
    if kind == ENTRY_KIND_FILE:
        return "verified" if flags and all(flags) else "partial"
    if any(flags):
        return "partial"
    return "needs_decode"


def _render_group(group: FileGroup, file_id: str) -> dict[str, Any]:
    kind = entry_kind_for_path(group.vfs_path)
    used_names: set[str] = set()
    structs: list[dict[str, Any]] = []
    for record in group.structs:
        record.name = _unique_name(record.name, record.hash, used_names)
        structs.append(_render_struct(record, kind))
    return {
        "id": file_id,
        "entry_kind": "file" if kind == ENTRY_KIND_FILE else "decoded_schema",
        "vfs_path": group.vfs_path if kind == ENTRY_KIND_FILE else "",
        "format": _group_format(group),
        "status": _file_status(kind, structs),
        "summary": _file_summary(group, kind),
        "source_notes": _source_notes(group, kind),
        "structs": structs,
    }


def _assign_ids(groups: list[FileGroup]) -> list[tuple[str, FileGroup]]:
    used: set[str] = set()
    assigned: list[tuple[str, FileGroup]] = []
    for group in groups:
        base = group.slug()
        candidate = base
        number = 2
        while candidate in used:
            candidate = f"{base}-{number}"
            number += 1
        used.add(candidate)
        assigned.append((candidate, group))
    return assigned


def render_documents(records: list[StructRec]) -> dict[str, dict[str, Any]]:
    grouped = _group_records(records)
    documents: dict[str, dict[str, Any]] = {}
    for domain in OUTPUT_DOMAINS:
        groups = grouped.get(domain) or []
        if not groups:
            continue
        title, description = DOMAIN_META[domain]
        files = [_render_group(group, file_id) for file_id, group in _assign_ids(groups)]
        documents[domain] = {
            "schema": SCHEMA,
            "domain": domain,
            "title": title,
            "description": description,
            "files": files,
        }
    return documents


def build_documents(
    xml_doc: object = None,
    psin_doc: object = None,
    dict_doc: object = None,
    vfs_doc: object = None,
) -> dict[str, dict[str, Any]]:
    """Convert in-memory extracts into domain documents keyed by domain slug."""
    forbidden: set[str] = set()
    for node in (xml_doc, psin_doc, dict_doc, vfs_doc):
        if node is not None:
            _collect_forbidden(node, forbidden)
    names = load_name_dict(dict_doc)
    vfs_map = load_vfs_map(vfs_doc)
    records = parse_xml_document(xml_doc, names)
    records.extend(parse_psin_document(psin_doc, names))
    records = merge_structs(records)
    for record in records:
        _assign_paths(record, vfs_map)
        _classify_record(record)
    documents = render_documents(records)
    payload = json.dumps(documents, ensure_ascii=False, sort_keys=True)
    _assert_copyright_safe(payload, forbidden)
    return documents


def write_documents(documents: dict[str, dict[str, Any]], out_dir: Path) -> list[Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    written: list[Path] = []
    for domain in OUTPUT_DOMAINS:
        document = documents.get(domain)
        if document is None:
            continue
        path = out_dir / f"{domain}.json"
        text = json.dumps(document, indent=2, ensure_ascii=False, allow_nan=False) + "\n"
        path.write_text(text, encoding="utf-8", newline="\n")
        written.append(path)
    return written


def _count(document: dict[str, Any]) -> tuple[int, int]:
    structs = 0
    fields = 0
    for file_doc in document["files"]:
        for struct in file_doc["structs"]:
            structs += 1
            fields += len(struct["fields"])
    return structs, fields


def main(argv: Optional[list[str]] = None) -> int:
    _configure_stdio()
    parser = argparse.ArgumentParser(
        description=(
            "Build copyright-safe vise.tuning_meta.v1 datasets. "
            "Writes wanted-law.json, vehicles-handling.json, weapons-combat.json, "
            "peds-ai.json, world-weather.json, and ui-shops.json when those domains "
            "have rows. core-tuning.json is written only for leftovers. "
            "A domain file is omitted when it would be empty."
        )
    )
    parser.add_argument("--xml-schemas", type=Path, help="Plain-text XML schema summary JSON")
    parser.add_argument("--psin-schemas", type=Path, help="LSCH/LENM/PMAP schema summary JSON")
    parser.add_argument("--dict", dest="dict_path", type=Path, help="JOAAT32 hash to name dictionary")
    parser.add_argument("--vfs-map", type=Path, help="Struct or blob id to VFS path map")
    parser.add_argument("--out-dir", type=Path, required=True, help="Directory for domain JSON files")
    args = parser.parse_args(argv)
    if args.xml_schemas is None and args.psin_schemas is None:
        print("error: pass --xml-schemas or --psin-schemas", file=sys.stderr)
        return 2
    try:
        xml_doc = load_json(args.xml_schemas) if args.xml_schemas else None
        psin_doc = load_json(args.psin_schemas) if args.psin_schemas else None
        dict_doc = load_json(args.dict_path) if args.dict_path else None
        vfs_doc = load_json(args.vfs_map) if args.vfs_map else None
        documents = build_documents(xml_doc, psin_doc, dict_doc, vfs_doc)
        written = write_documents(documents, args.out_dir)
    except ExtractError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    if not written:
        print("no domain files")
        return 0
    for path in written:
        document = documents[path.stem]
        structs, fields = _count(document)
        print(f"{path.name}: files={len(document['files'])} structs={structs} fields={fields}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
