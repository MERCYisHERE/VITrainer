"""Synthetic RBF0 fixtures. No game bytes."""

import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import rbf0_to_xml as r  # noqa: E402


def _name(text: str) -> bytes:
    raw = text.encode("utf-8")
    return struct.pack("<H", len(raw)) + raw


def _desc(index: int, data_type: int, name: str | None) -> bytes:
    blob = bytes([index, data_type])
    if name is not None:
        blob += _name(name)
    return blob


def _struct_fields(pending: int = 0) -> bytes:
    return struct.pack("<HHH", 0, 0, pending)


def classic(*records: bytes, tail: bytes = b"") -> bytes:
    return b"RBF0" + b"".join(records) + tail


def v1_root(name: str, pending: int, *records: bytes) -> bytes:
    header = b"RBF0" + r.V1_MARK + struct.pack("<HH", 1, 0)
    return header + _name(name) + _struct_fields(pending) + b"".join(records)


class ClassicLayout(unittest.TestCase):
    def test_root_attribute_and_nested_struct(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "Root") + _struct_fields(1),
            _desc(1, r.TYPE_INT, "count") + struct.pack("<I", 7),
            _desc(2, r.TYPE_STRUCT, "Child") + _struct_fields(1),
            _desc(3, r.TYPE_BOOL_TRUE, "on"),
            _desc(4, r.TYPE_STRING, "label") + _name("a&b<c>"),
            bytes([0xFF, 0xFF]),
            bytes([0xFF, 0xFF]),
            tail=b"\xff",
        )
        node, meta = r.decode_rbf(blob)
        self.assertEqual(meta["layout"], "classic")
        self.assertFalse(meta["wide_scalars"])
        self.assertEqual(node.name, "Root")
        self.assertEqual(node.attrs, [("count", "7")])
        self.assertEqual(node.kids[0][0], "Child")
        child = node.kids[0][1]
        self.assertEqual(child.attrs, [("on", "true")])
        self.assertEqual(child.kids[0], ("label", "a&b<c>"))
        xml = r.to_xml(node)
        self.assertIn('count="7"', xml)
        self.assertIn("<Child on=\"true\">", xml)
        self.assertIn("a&amp;b&lt;c&gt;", xml)
        self.assertTrue(xml.startswith('<?xml version="1.0" encoding="utf-8"?>'))

    def test_float_vec3_bool_false_and_bytes(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "Item") + _struct_fields(0),
            _desc(1, r.TYPE_FLOAT, "scale") + struct.pack("<f", 1.5),
            _desc(2, r.TYPE_VEC3, "pos") + struct.pack("<fff", 1.0, 2.0, 3.0),
            _desc(3, r.TYPE_BOOL_FALSE, "off"),
            bytes([r.OP_BYTES, r.OP_CLOSE]) + struct.pack("<i", 4) + b"note",
            bytes([0xFF, 0xFF]),
        )
        node, meta = r.decode_rbf(blob)
        self.assertEqual(meta["opcodes"]["float"], 1)
        self.assertEqual(meta["opcodes"]["vec3"], 1)
        self.assertEqual(node.kids[2], ("off", False))
        xml = r.to_xml(node)
        self.assertIn("<scale>", xml)
        self.assertIn("<pos>1.0 2.0 3.0</pos>", xml)
        self.assertIn("<off>false</off>", xml)
        self.assertIn("note", xml)

    def test_reused_descriptor(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "List") + _struct_fields(0),
            _desc(1, r.TYPE_INT, "n") + struct.pack("<I", 1),
            _desc(1, r.TYPE_INT, None) + struct.pack("<I", 2),
            bytes([0xFF, 0xFF]),
        )
        node, meta = r.decode_rbf(blob)
        self.assertEqual(meta["descriptors"], 2)
        self.assertEqual([item[1] for item in node.kids], [1, 2])


class V1Layout(unittest.TestCase):
    def test_wide_int_float_and_attribute_quote(self):
        records = (
            _desc(1, r.TYPE_STRING, "title") + _name('say "hi"'),
            _desc(2, r.TYPE_INT, "big") + struct.pack("<q", -3),
            _desc(3, r.TYPE_FLOAT, "gain") + struct.pack("<If", 0x10, 2.0),
            _desc(4, r.TYPE_STRUCT, "Inner") + _struct_fields(0),
            _desc(5, r.TYPE_VEC3, "dir") + struct.pack("<ffffff", 0, 1.0, 0, 0.0, 0, -1.0),
            bytes([0xFF, 0xFF]),
            bytes([0xFF, 0xFF]),
        )
        blob = v1_root("Tune", 1, *records)
        node, meta = r.decode_rbf(blob)
        self.assertEqual(meta["layout"], "v1")
        self.assertEqual(meta["version"], 1)
        self.assertTrue(meta["wide_scalars"])
        self.assertEqual(node.attrs, [("title", 'say "hi"')])
        self.assertEqual(node.kids[0], ("big", -3))
        self.assertEqual(node.kids[1][1][0], "float")
        xml = r.to_xml(node)
        self.assertIn("say &quot;hi&quot;", xml)
        self.assertIn("<big>-3</big>", xml)
        self.assertIn("00000010:", xml)
        self.assertIn("<dir>1.0 0.0 -1.0</dir>", xml)

    def test_positive_wide_int_drops_zero_high(self):
        blob = v1_root(
            "N",
            0,
            _desc(1, r.TYPE_INT, "v") + struct.pack("<II", 9, 0),
            bytes([0xFF, 0xFF]),
        )
        node, _meta = r.decode_rbf(blob)
        self.assertEqual(node.kids[0], ("v", 9))


class Malformed(unittest.TestCase):
    def test_missing_magic(self):
        with self.assertRaises(r.RbfError):
            r.decode_rbf(b"XXXX")

    def test_truncated_classic(self):
        with self.assertRaises(r.RbfError):
            r.decode_rbf(b"RBF0" + bytes([0, r.TYPE_STRUCT]))

    def test_truncated_v1_header(self):
        with self.assertRaises(r.RbfError):
            r.decode_rbf(b"RBF0" + r.V1_MARK + struct.pack("<H", 1))

    def test_bad_version(self):
        blob = b"RBF0" + r.V1_MARK + struct.pack("<HH", 2, 0) + _name("A") + _struct_fields(0)
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_broken_close(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "A") + _struct_fields(0),
            bytes([0xFF, 0x00]),
        )
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_close_with_pending(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "A") + _struct_fields(1),
            bytes([0xFF, 0xFF]),
        )
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_descriptor_out_of_range(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "A") + _struct_fields(0),
            bytes([5, r.TYPE_INT]) + struct.pack("<I", 1),
            bytes([0xFF, 0xFF]),
        )
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_negative_bytes_length(self):
        blob = classic(
            _desc(0, r.TYPE_STRUCT, "A") + _struct_fields(0),
            bytes([r.OP_BYTES, r.OP_CLOSE]) + struct.pack("<i", -1),
            bytes([0xFF, 0xFF]),
        )
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_nul_in_name(self):
        blob = b"RBF0" + bytes([0, r.TYPE_STRUCT]) + struct.pack("<H", 2) + b"a\x00" + _struct_fields(0)
        with self.assertRaises(r.RbfError):
            r.decode_rbf(blob)

    def test_empty(self):
        with self.assertRaises(r.RbfError):
            r.decode_rbf(b"")
