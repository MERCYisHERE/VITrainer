import json
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

from tools.rpf9_meta_inspect import (
    BLOCK_BYTES,
    CHKS_SEED,
    inspect_psin,
    jenkins_checksum,
    required_length,
    scan_bytes,
    schema_summary,
)


def _chunk(tag: str, payload: bytes = b"") -> bytes:
    return tag.encode("ascii") + struct.pack(">I", 8 + len(payload)) + payload


def build_psin(sections: dict[str, bytes] | None = None, platform: bytes = b"SCAR") -> bytes:
    sections = sections or {}
    order = ("PSIN", "LSCH", "LENM", "LSNS", "LGID", "LRSC")
    body = b"".join(_chunk(tag, sections.get(tag, b"")) for tag in order)
    total = len(body) + 20
    trailer = len(body)
    raw = bytearray(body + b"CHKS" + struct.pack(">III", 20, total, 0) + platform)
    digest = jenkins_checksum(bytes(raw), trailer)
    raw[trailer + 12:trailer + 16] = struct.pack(">I", digest)
    return bytes(raw)


def _page(payload: bytes) -> bytes:
    compressed = zlib.compress(payload)
    return compressed + b"\x00" * ((16 - (len(compressed) % 16)) % 16)


class PsinChecksumTests(unittest.TestCase):
    def test_seed_and_valid_container(self):
        self.assertEqual(CHKS_SEED, 0x3FAC7125)
        payload = build_psin({"LSCH": b"CVehicleModelInfo\x00"})
        inspected = inspect_psin(payload)
        self.assertIsNotNone(inspected)
        self.assertTrue(inspected["verified"])
        self.assertEqual(inspected["stored_checksum"], jenkins_checksum(payload, inspected["sections"][-1]["offset"]))
        self.assertIn("CVehicleModelInfo", inspected["strings"])
        self.assertEqual(required_length(payload), len(payload))

    def test_signed_byte_fold_changes_high_bit(self):
        low = build_psin({"PSIN": b"\x01"})
        high = build_psin({"PSIN": b"\xff"})
        self.assertNotEqual(inspect_psin(low)["stored_checksum"], inspect_psin(high)["stored_checksum"])

    def test_checksum_window_is_zeroed(self):
        payload = bytearray(build_psin())
        trailer = required_length(bytes(payload)) - 20
        original = jenkins_checksum(bytes(payload), trailer)
        payload[trailer + 8] ^= 0xFF
        payload[trailer + 15] ^= 0x5A
        self.assertEqual(jenkins_checksum(bytes(payload), trailer), original)

    def test_corrupted_checksum_rejected_by_scan(self):
        payload = bytearray(build_psin({"LGID": b"meta/test"}))
        payload[-5] ^= 0x01
        packed = _page(bytes(payload))
        result = scan_bytes(packed)
        self.assertEqual(result["psin_count"], 0)
        self.assertFalse(inspect_psin(bytes(payload))["verified"])

    def test_map_layout_required_length(self):
        parts = [_chunk(tag) for tag in ("PSIN", "PMAP", "PSCH", "PSIG", "STDN", "STNS")]
        body = b"".join(parts)
        total = len(body) + 20
        raw = bytearray(body + b"CHKS" + struct.pack(">III", 20, total, 0) + b"MAP1")
        digest = jenkins_checksum(bytes(raw), len(body))
        raw[len(body) + 12:len(body) + 16] = struct.pack(">I", digest)
        self.assertTrue(inspect_psin(bytes(raw))["verified"])
        self.assertEqual([section["tag"] for section in inspect_psin(bytes(raw))["sections"]],
                         ["PSIN", "PMAP", "PSCH", "PSIG", "STDN", "STNS", "CHKS"])


class XmlRecoveryTests(unittest.TestCase):
    def test_single_block_xml(self):
        document = b"<?xml version='1.0'?><CMapTypes><Item type='car'/></CMapTypes>"
        result = scan_bytes(_page(document))
        self.assertEqual(result["xml_count"], 1)
        self.assertEqual(result["entries"][0]["root"], "CMapTypes")
        self.assertIn("type", result["entries"][0]["tags"]["Item"]["attributes"])

    def test_multiblock_64k_xml(self):
        head = b"<?xml version='1.0'?><Root>"
        part1 = head + b"A" * (BLOCK_BYTES - len(head))
        self.assertEqual(len(part1), BLOCK_BYTES)
        part2 = b"</Root>\n"
        first = zlib.compress(part1)
        gap = (16 - (len(first) % 16)) % 16
        blob = first + b"\x00" * gap + zlib.compress(part2)
        result = scan_bytes(blob)
        self.assertEqual(result["xml_count"], 1)
        self.assertEqual(result["entries"][0]["root"], "Root")
        self.assertGreater(result["entries"][0]["bytes"], BLOCK_BYTES)

    def test_malformed_xml_rejected(self):
        document = b"<?xml version='1.0'?><Root><Item></Root>"
        result = scan_bytes(_page(document))
        self.assertEqual(result["xml_count"], 0)

    def test_rbf0_detected(self):
        result = scan_bytes(_page(b"RBF0" + b"\x00" * 12))
        self.assertEqual(result["rbf0_count"], 1)

    def test_uncompressed_xml_page(self):
        document = b"<?xml version='1.0'?><Meta><Flag>ON</Flag></Meta>"
        padded = document + b"\x00" * (4096 - len(document))
        result = scan_bytes(padded)
        self.assertEqual(result["xml_count"], 1)
        self.assertEqual(result["entries"][0]["encoding"], "raw")


class SchemaSummaryTests(unittest.TestCase):
    def test_schema_summary_types_and_ranges(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "sample.xml").write_text(
                "<Defs>"
                "<Item type='car' value='1'/>"
                "<Item type='boat' value='4'/>"
                "<Item type='car' value='2'/>"
                "</Defs>",
                encoding="utf-8",
            )
            summary = schema_summary(root)
            self.assertEqual(summary["file_count"], 1)
            self.assertEqual(summary["root_tags"], {"Defs": 1})
            nodes = {node["tag"]: node for node in summary["schemas"][0]["nodes"]}
            self.assertEqual(nodes["Item"]["attributes"]["value"]["min"], 1)
            self.assertEqual(nodes["Item"]["attributes"]["value"]["max"], 4)
            self.assertEqual(nodes["Item"]["attributes"]["type"]["values"], ["boat", "car"])
            encoded = json.dumps(summary)
            self.assertNotIn("<?xml", encoded)


if __name__ == "__main__":
    unittest.main()
