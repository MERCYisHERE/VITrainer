"""UTF-8 decode and --charset ranges for the UI kit atlas.

The shipped atlas stays the Latin glyph set (the Luau watcher cap is 262144
bytes). Cyrillic and CJK are opt-in ranges; lookup is by scalar, not a
256-slot table.
"""
from __future__ import annotations

import importlib.util
import os
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
SCRIPT = os.path.join(ROOT, "scripts", "make-ui-kit-atlas.py")


def load_maker():
    spec = importlib.util.spec_from_file_location("make_ui_kit_atlas", SCRIPT)
    if spec is None or spec.loader is None:
        raise RuntimeError(SCRIPT)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


maker = load_maker()


class UnicodeAtlas(unittest.TestCase):
    def test_ascii_and_latin1_round_trip(self) -> None:
        self.assertEqual(maker.decode_utf8(b"Hello"), [0x48, 0x65, 0x6C, 0x6C, 0x6F])
        self.assertEqual(maker.decode_utf8(b"A"), [0x41])
        self.assertEqual(maker.decode_utf8("é".encode()), [0xE9])
        self.assertEqual(maker.decode_utf8(b"\xE9"), [0xE9])

    def test_cyrillic_and_cjk(self) -> None:
        self.assertEqual(maker.decode_utf8("Привет".encode()), [0x041F, 0x0440, 0x0438, 0x0432, 0x0435, 0x0442])
        self.assertEqual(maker.decode_utf8("中文".encode()), [0x4E2D, 0x6587])
        self.assertEqual(maker.decode_utf8("日本語".encode()), [0x65E5, 0x672C, 0x8A9E])
        self.assertEqual(maker.decode_utf8("한국어".encode()), [0xD55C, 0xAD6D, 0xC5B4])
        self.assertEqual(maker.decode_utf8("A中".encode())[0], 0x41)

    def test_truncated_does_not_run_away(self) -> None:
        self.assertEqual(maker.decode_utf8(b"\xE4\xB8"), [0xE4, 0xB8])
        self.assertEqual(maker.decode_utf8(b"\xD0"), [0xD0])
        self.assertEqual(maker.decode_utf8(b"\xE4\xB8Z"), [0xE4, 0xB8, 0x5A])
        self.assertEqual(maker.decode_utf8(b""), [])

    def test_charset_ranges(self) -> None:
        latin = maker.charset_codes("latin")
        self.assertEqual(latin[0], 32)
        self.assertEqual(latin[94], 126)
        self.assertIn(0x20AC, latin)
        cyr = maker.charset_codes("cyrillic")
        self.assertEqual(cyr[0], 0x0400)
        self.assertEqual(cyr[-1], 0x04FF)
        self.assertEqual(len(cyr), 256)
        cjk = maker.charset_codes("cjk")
        self.assertEqual(cjk[0], 0x3000)
        self.assertIn(0x4E2D, cjk)
        self.assertIn(0xAC00, cjk)
        self.assertEqual(cjk[-1], 0xD7AF)
        everything = maker.charset_codes("all")
        self.assertEqual(everything[0], 32)
        self.assertIn(0x041F, everything)
        self.assertIn(0x65E5, everything)
        self.assertLess(len(latin), 200)
        font = os.path.join(ROOT, "scripts", "lib", "ui_kit_font.luau")
        self.assertLess(os.path.getsize(font), 262144)

    def test_unknown_charset(self) -> None:
        with self.assertRaises(SystemExit):
            maker.charset_codes("greek")


if __name__ == "__main__":
    unittest.main()
