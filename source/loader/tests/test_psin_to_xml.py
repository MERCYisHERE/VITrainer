"""Synthetic PSIN fixtures. No game bytes."""

import struct
import sys
import unittest
import zlib
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import psin_to_xml as p  # noqa: E402


def chunk(tag, payload):
    return tag.encode("ascii") + struct.pack(">I", 8 + len(payload)) + payload


def finish_from_body(body, platform=0x7A707070):
    parts_body = body
    trailer_at = len(parts_body)
    blob = parts_body + b"CHKS" + struct.pack(">I", 20) + b"\x00" * 12
    length = len(blob)
    blob = bytearray(blob)
    struct.pack_into(">I", blob, trailer_at + 8, length)
    struct.pack_into(">I", blob, trailer_at + 16, platform)
    digest = p.chks_hash(bytes(blob), trailer_at)
    struct.pack_into(">I", blob, trailer_at + 12, digest)
    return bytes(blob)


def finish(parts, platform=0x7A707070):
    body = b"".join(parts)
    trailer_at = len(body)
    blob = body + b"CHKS" + struct.pack(">I", 20) + b"\x00" * 12
    length = len(blob)
    blob = bytearray(blob)
    struct.pack_into(">I", blob, trailer_at + 8, length)
    struct.pack_into(">I", blob, trailer_at + 16, platform)
    digest = p.chks_hash(bytes(blob), trailer_at)
    struct.pack_into(">I", blob, trailer_at + 12, digest)
    return bytes(blob)


def lsch_blob():
    schema = struct.pack("<IIQ", 0x1638FDAA, 20, 0xAAAAAAAAAAAAAAAA)
    instance = struct.pack("<IiB", 0x474E2A30, 0, 0xB0) + b"\x00" * 11
    instance += b"\x00" * (p.align16(len(instance)) - len(instance))
    psin = chunk("PSIN", schema + instance)

    member = struct.pack("<IIBBHI", 0xF249CB70, 0, 0x15, 0, 0, 0)
    marker = struct.pack("<IIBBHI", 0x00000010, 0, 0x01, 0, 0, 0)
    struct_rec = struct.pack("<II", 0x1638FDAA, 0) + bytes(8) + struct.pack("<Q", 0xAAAAAAAAAAAAAAAA)
    struct_rec += struct.pack("<IHH", 20, 0, 2)
    lsch = chunk("LSCH", struct_rec + member + marker)
    enum_rec = struct.pack("<IIQHH", 0xF27FC51A, 0, 0xEEEEEEEEEEEEEEEE, 2, 0)[:0x14]
    enum_rec = struct.pack("<II", 0xF27FC51A, 0) + struct.pack("<Q", 0xEEEEEEEEEEEEEEEE)
    enum_rec += struct.pack("<HBB", 2, 0, 0) + b"\x00" * 4
    values = struct.pack("<qII", 0, 0x9CB65B34, 0) + struct.pack("<qII", 1, 0x7C9D06A2, 0)
    lenm = chunk("LENM", enum_rec + values)
    lsns = chunk("LSNS", struct.pack("<III", 0, 0x00010101, 4) + b"test")
    lgid = chunk("LGID", b"")
    lrsc = bytearray(0x50)
    struct.pack_into("<HHH", lrsc, 0x38, 1, 1, 1)
    return finish([psin, lsch, lenm, lsns, lgid, chunk("LRSC", bytes(lrsc))])


def pmap_blob():
    schema = struct.pack("<IIQ", 0x06A04D25, 4, 0xAAAAAAAAAAAAAAAA)
    instance = struct.pack("<f", 1.5) + b"\x00" * 12
    psin = chunk("PSIN", schema + instance)
    pmap = chunk("PMAP", struct.pack(">I", 1) + b"\x00" * 8)
    # directory count 2: struct then enum
    # struct def at 0x0C+16 = 0x1C
    member = struct.pack(">I", 0xAABBCCDD) + bytes([0x07, 0x00]) + struct.pack(">H", 0) + struct.pack(">HH", 0, 0)
    struct_def = bytes([0, 0]) + struct.pack(">H", 1) + struct.pack(">I", 4) + struct.pack(">H", 0) + b"\x00\x00" + member
    enum_name = struct.pack(">I", 0x11111111)
    enum_val = struct.pack(">q", 7)
    enum_def = bytes([1, 0]) + struct.pack(">H", 1) + enum_name + b"\x00" * 4 + enum_val
    # header: magic is outside payload; offsets are from chunk start.
    # We'll build payload then wrap.
    # count at +8, directory at +0x0C. Definitions must sit after directory.
    directory = struct.pack(">II", 0x06A04D25, 0) + struct.pack(">II", 0xF27FC51A, 0)
    # placeholder offsets filled after we know positions
    head = struct.pack(">I", 2) + directory
    struct_at = 8 + len(head)  # chunk-relative: header 8 + payload head
    # Wait: chunk = tag(4)+size(4)+payload. def_off is from header, so payload offset + 8.
    struct_at = 8 + len(head)
    enum_at = struct_at + len(struct_def)
    directory = struct.pack(">II", 0x06A04D25, struct_at) + struct.pack(">II", 0xF27FC51A, enum_at)
    payload = struct.pack(">I", 2) + directory + struct_def + enum_def
    psch = chunk("PSCH", payload)
    psig = chunk("PSIG", struct.pack("<II", 0x10, 0x20))
    stns = chunk("STNS", struct.pack("<III", 0, 0x00010101, 0))
    return finish([psin, pmap, psch, psig, stns])


class PsinTests(unittest.TestCase):
    def test_hash_ignores_checksum_window(self):
        blob = bytearray(lsch_blob())
        info = p.verify_chks(blob)
        self.assertIsNotNone(info)
        trailer = info["sections"][-1][1]
        blob[trailer + 12] ^= 0xFF
        self.assertIsNone(p.verify_chks(bytes(blob)))

    def test_lsch_skips_markers_and_reads_fields(self):
        decoded = p.decode_blob(lsch_blob(), {0xF249CB70: "m_hash"})
        xml = p.to_xml(decoded, 0x13000)
        self.assertIn('layout="LSCH"', xml)
        self.assertIn('vi_type="u32"', xml)
        self.assertIn('name="m_hash"', xml)
        self.assertIn(">1196304944<", xml)
        self.assertNotIn("0x00000010", xml)
        self.assertEqual(decoded["enums"][0]["values"][0]["hash"], 0x9CB65B34)
        self.assertIn("test", decoded["strings"])

    def test_remap_and_pmap(self):
        self.assertEqual(p.remap_type(0x07, 0), 0x21)
        self.assertEqual(p.remap_type(0x0E, 1), 0x62)
        self.assertEqual(p.remap_type(0x0B, 1), 0x42)
        self.assertEqual(p.remap_type(0x08, 0), 0)
        decoded = p.decode_blob(pmap_blob())
        self.assertEqual(decoded["layout"], "PMAP")
        self.assertEqual(decoded["structs"][0]["members"][0]["type"], 0x21)
        self.assertEqual(decoded["enums"][0]["values"][0]["value"], 7)
        xml = p.to_xml(decoded)
        self.assertIn('vi_type="f32"', xml)
        self.assertIn("1.5", xml)

    def test_extra_chunk_still_verifies(self):
        blob = pmap_blob()
        # Rebuild is covered by inserting a legal extra tag before CHKS.
        head, chks = blob[:-20], blob[-20:]
        extra = chunk("STFN", b"\x00" * 4)
        # Checksum window moves, so recompute through finish() pieces is heavier;
        # call the walker on a freshly hashed buffer.
        body = head + extra
        merged = finish_from_body(body)
        info = p.verify_chks(merged)
        self.assertIsNotNone(info)
        self.assertIn("STFN", [s[0] for s in info["sections"]])

    def test_zlib_roundtrip_page(self):
        blob = lsch_blob()
        packed = zlib.compress(blob)
        buf = bytearray(p.PAGE)
        buf[:len(packed)] = packed
        self.assertTrue(p._probe_psin(buf, 0))
        inflated = p.inflate_at(buf, 0, p.MAX_BYTES)
        self.assertIsNotNone(inflated)
        self.assertEqual(inflated[0], blob)


if __name__ == "__main__":
    unittest.main()
