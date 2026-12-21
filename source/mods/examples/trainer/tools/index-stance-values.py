"""Join vehicle shop parts to their wheel measurements in extracted vehicle metadata."""

import argparse
import math
import struct
from collections import defaultdict
from pathlib import Path


CAMBER = {0x22102152, 0xF75A745A, 0x96C92330}
TRACK = {0x2709D15C, 0x45331854, 0x7C20A488}
RIM = {0x39D5E253, 0xC603838C, 0x8CBB1281}
LINEAR = {
    **dict.fromkeys((0x70CC453C, 0x011A656D, 0xF58F0E57), 32),  # Radius
    **dict.fromkeys((0xAFF34718, 0x5B3D6626, 0x3E67C803), 36),  # Width
    **dict.fromkeys((0x8B99C9BC, 0xE2CC7268, 0x79259AC6), 44),  # Spacing
    **dict.fromkeys((0x6132676B, 0x53C722E4, 0x3DB98196), 56),  # Offset
}
RIDE_HEIGHT = {0x5DABD1FE, 0xD2BA6A19, 0xE6DE018F}
SLOTS = CAMBER | TRACK | RIM | LINEAR.keys() | RIDE_HEIGHT
SHOP_PART = 0x0CAEF606
WHEEL_SETTINGS = 0x9A172293


def read_file(data, parts, settings, handling_links):
    def u32(at):
        return struct.unpack_from("<I", data, at)[0]

    def u16(at):
        return struct.unpack_from("<H", data, at)[0]

    def offset(at):
        return u32(at) & 0x0FFFFFFF

    def table(start, count, stride):
        return range(start, start + count * stride, stride)

    if data[16:21] not in (b"0DRPz", b"0DRP{") or SHOP_PART.to_bytes(4, "little") not in data:
        return
    types = {u32(at): u32(at + 24) for at in table(offset(0x28), u16(0x48), 32)}
    blocks = [(u32(at), u32(at + 4), offset(at + 8)) for at in table(offset(0x38), u16(0x4C), 16)]
    for kind, size, start in blocks:
        if kind == 0xB8A87455 and types.get(kind) == 24:
            for at in range(start, start + size - 23, 24):
                handling_links[u32(at + 8)].add(u32(at + 16))
            continue
        if not (kind in (SHOP_PART, WHEEL_SETTINGS) and types.get(kind) == 72):
            continue
        for at in range(start, start + size - 71, 72):
            item = u32(at + 8)
            if kind == WHEEL_SETTINGS:
                values = struct.unpack_from("<11f", data, at + 24)
                if all(math.isfinite(value) for value in values):
                    settings[item].add(values)
                continue
            slot = u32(at + 12)
            if slot not in SLOTS:
                continue
            count = u32(at + 48)
            ref, = struct.unpack_from("<Q", data, at + 56)
            block = (ref & 0xFFF) - 1
            if not 0 <= block < len(blocks):
                continue
            tag, length, base = blocks[block]
            start_in_block = ref >> 20
            if tag == 0x4A and 0 < count <= 32 and start_in_block + count * 4 <= length:
                ids = struct.unpack_from(f"<{count}I", data, base + start_in_block)
                parts[slot, item].add(ids)


def measures(slot, rows):
    def distinct(field, convert):
        return {convert(row[(field - 24) // 4]) for row in rows}

    if not rows:
        return None
    tenth_mm = lambda value: round(value * 10000)
    if slot in TRACK:
        # Separate settings records provide track and spacer offsets. Zero in a record for the
        # other adjustment is its neutral value.
        primary = distinct(40, tenth_mm) - {0}
        secondary = distinct(44, tenth_mm) - {0}
        if len(primary) <= 1 and len(secondary) <= 1:
            return next(iter(primary), 0), next(iter(secondary), 0)
        return None
    if slot in CAMBER:
        values = distinct(48, lambda value: round(math.degrees(value) * 100))
    elif slot in RIM:
        values = distinct(28, lambda value: round(value * 1000)) - {0}
    else:
        values = distinct(LINEAR[slot], tenth_mm)
    if len(values) == 1:
        return next(iter(values)), 0
    return None


def read_ride_heights(data):
    """Follow the linked handling override to its suspension raise/lower property."""
    if data[:4] != b"PSIN":
        raise ValueError("Expected the vehiclehandling PSIN resource")
    groups = []
    at = 8
    while data[at + 8:at + 16] == b"\xaa" * 8:
        groups.append(struct.unpack_from("<II", data, at))
        at += 16
    start = (at + 15) & ~15
    blocks = []
    for group, size in groups:
        blocks.append((group, start, size))
        start = (start + size + 15) & ~15

    def resolve(ref, group, length):
        block = (ref & 0xFFF) - 1
        displacement = ref >> 20
        if not 0 <= block < len(blocks):
            return None
        kind, start, size = blocks[block]
        if kind == group and displacement + length <= size and start + displacement + length <= len(data):
            return start + displacement
        return None

    def reference(offset):
        return struct.unpack_from("<Q", data, offset)[0]

    heights = defaultdict(set)
    for group, start, size in blocks:
        if group != 0x90779A14 or size % 72 or start + size > len(data):
            continue
        for at in range(start, start + size, 72):
            item = struct.unpack_from("<I", data, at + 8)[0]
            refs = resolve(reference(at + 24), 7, 8)
            if refs is None:
                continue
            override = resolve(reference(refs), 0x634DEA4C, 24)
            if override is None:
                continue
            axle = resolve(reference(override + 16), 0xD14BD400, 24)
            if axle is None:
                continue
            count = struct.unpack_from("<I", data, axle + 8)[0]
            if not 0 < count <= 32:
                continue
            properties = resolve(reference(axle + 16), 0x53902009, count * 16)
            if properties is None:
                continue
            for index in range(count):
                property_id, value_kind, value = struct.unpack_from("<IIf", data, properties + index * 16)
                if property_id == 0x72D22009 and value_kind == 1 and math.isfinite(value):
                    heights[item].add(round(value * 10000))
    return heights


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("metadata", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--handling", type=Path, help="Extracted data/vehiclehandling PSIN resource")
    args = parser.parse_args()
    parts, settings, handling_links = defaultdict(set), defaultdict(set), defaultdict(set)
    heights = read_ride_heights(args.handling.read_bytes()) if args.handling else {}
    for file in args.metadata.iterdir():
        if not file.is_file():
            continue
        try:
            read_file(file.read_bytes(), parts, settings, handling_links)
        except struct.error:
            continue
    records = []
    for (slot, item), definitions in sorted(parts.items()):
        values = set()
        for ids in definitions:
            if slot in RIDE_HEIGHT:
                linked = [heights.get(link, set()) for ref in ids for link in handling_links[ref]]
                values.add((next(iter(linked[0])), 0) if linked
                           and len(linked[0]) == 1 and all(item == linked[0] for item in linked) else None)
                continue
            if not all(settings.get(ref) for ref in ids):
                values.add(None)
                continue
            values.add(measures(slot, [row for ref in ids for row in settings[ref]]))
        if len(values) == 1 and None not in values:
            primary, secondary = next(iter(values))
            records.append(struct.pack("<IIii", slot, item, primary, secondary))
    if not records:
        raise ValueError("No unambiguous stance measurements found")
    args.output.write_bytes(b"".join(records))
    print(f"Wrote {len(records)} measured stance presets")


if __name__ == "__main__":
    main()

