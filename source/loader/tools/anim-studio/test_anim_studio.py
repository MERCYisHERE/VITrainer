#!/usr/bin/env python3
"""Tests for the local VISE Anim Studio."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import tempfile
import threading
import unittest
import urllib.error
import urllib.request
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "scripts" / "stream-anim"))

import server  # noqa: E402
import mrf_v19  # noqa: E402
import zcd_write  # noqa: E402

STUDIO = server.STUDIO_HEADER


class MockBridge(BaseHTTPRequestHandler):
    def log_message(self, fmt: str, *args: object) -> None:
        return

    def _read(self) -> bytes:
        length = int(self.headers.get("Content-Length", "0") or "0")
        return self.rfile.read(length) if length else b""

    def _json(self, payload: dict, status: int = 200) -> None:
        data = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def _hit(self, body: bytes) -> None:
        self.server.hits.append({  # type: ignore[attr-defined]
            "method": self.command,
            "path": self.path,
            "body": body,
            "authorization": self.headers.get("Authorization", ""),
        })

    def do_GET(self) -> None:  # noqa: N802
        self._hit(b"")
        if getattr(self.server, "redirect", False):
            self.send_response(302)
            self.send_header("Location", "http://example.com/steal")
            self.end_headers()
            return
        if self.path.split("?", 1)[0] == "/v1/health":
            self._json({
                "ok": True,
                "fps": 59.5,
                "luau_eval_ready": True,
                "vise_version": "test",
                "tick_count": 4,
            })
            return
        if self.path.split("?", 1)[0] == "/v1/scripts":
            self._json({"scripts": [{"name": "anim_graph_demo.luau"}]})
            return
        self._json({"error": "not found"}, 404)

    def do_POST(self) -> None:  # noqa: N802
        body = self._read()
        self._hit(body)
        if self.path.split("?", 1)[0] != "/v1/eval":
            self._json({"error": "not found"}, 404)
            return
        try:
            parsed = json.loads(body.decode("utf-8"))
        except json.JSONDecodeError:
            parsed = {}
        self._json({
            "ok": True,
            "result": {"echo": parsed.get("code", "")[:120]},
            "prints": [],
            "error": "",
            "elapsed_ms": 1,
        })


def start_http(handler: type[BaseHTTPRequestHandler], host: str = "127.0.0.1") -> ThreadingHTTPServer:
    ThreadingHTTPServer.allow_reuse_address = True
    httpd = ThreadingHTTPServer((host, 0), handler)
    httpd.hits = []  # type: ignore[attr-defined]
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    httpd.thread = thread  # type: ignore[attr-defined]
    return httpd


def stop_http(httpd: ThreadingHTTPServer) -> None:
    httpd.shutdown()
    httpd.server_close()


def call(port: int, method: str, path: str, body: object = None, raw: bytes | None = None,
         headers: dict | None = None, studio: bool = True) -> tuple[int, bytes]:
    data = raw
    hdrs = {}
    if studio:
        hdrs[STUDIO] = "1"
    if body is not None and raw is None:
        data = json.dumps(body).encode("utf-8")
        hdrs["Content-Type"] = "application/json"
    if headers:
        hdrs.update(headers)
    req = urllib.request.Request(f"http://127.0.0.1:{port}{path}", data=data, headers=hdrs, method=method)
    try:
        with urllib.request.urlopen(req, timeout=8) as resp:
            return int(resp.status), resp.read()
    except urllib.error.HTTPError as exc:
        return int(exc.code), exc.read()


class LoopbackTests(unittest.TestCase):
    def test_allows_literal_loopback(self) -> None:
        for url in (
            "http://127.0.0.1:7149",
            "http://127.0.0.1",
            "http://localhost:19660",
            "http://[::1]:7149",
            "https://127.0.0.2:9",
        ):
            self.assertTrue(server.is_loopback_url(url), url)
            self.assertTrue(server.devbridge_origin(url).startswith(("http://", "https://")))

    def test_rejects_routable_userinfo_and_paths(self) -> None:
        rejected = [
            "http://10.0.0.1:7149",
            "http://192.168.1.20:7149",
            "http://8.8.8.8",
            "http://169.254.169.254",
            "http://example.com",
            "http://127.0.0.1.example",
            "http://user:secret@127.0.0.1:7149",
            "http://127.0.0.1:7149@evil.example",
            "http://127.0.0.1:7149/v1/eval",
            "http://127.0.0.1:7149/?q=1",
            "file:///C:/Windows",
            "ftp://127.0.0.1",
            "",
            "http://2130706433",
            "http://0x7f000001",
        ]
        hosts_with_a_path = {
            "http://127.0.0.1:7149/v1/eval",
            "http://127.0.0.1:7149/?q=1",
        }
        for url in rejected:
            if url not in hosts_with_a_path:
                self.assertFalse(server.is_loopback_url(url), url)
            with self.assertRaises(server.LoopbackError):
                server.devbridge_origin(url)

    def test_proxy_disables_env_proxies(self) -> None:
        proxy = server.DevBridgeProxy("http://127.0.0.1:9", timeout=0.4)
        found = [h for h in proxy.opener.handlers if isinstance(h, urllib.request.ProxyHandler)]
        self.assertTrue(found)
        self.assertEqual(found[0].proxies, {})

    def test_mutated_origin_is_refused(self) -> None:
        proxy = server.DevBridgeProxy("http://127.0.0.1:9", timeout=0.4)
        proxy.origin = "http://8.8.8.8:80"
        with self.assertRaises(server.LoopbackError):
            proxy.eval("return 1")

    def test_bind_is_loopback_only(self) -> None:
        with self.assertRaises(server.LoopbackError):
            server.make_server("0.0.0.0", 0, "http://127.0.0.1:9")


class GraphTests(unittest.TestCase):
    def test_json_round_trip_and_luau_facts(self) -> None:
        graph, warnings = server.normalize_graph(server.PRESETS[0]["graph"])
        self.assertEqual(warnings, [])
        self.assertEqual(server.deserialize_graph(server.serialize_graph(graph)), graph)
        source, again = server.export_luau(graph)
        self.assertEqual(again, [])
        self.assertEqual(server.graph_from_export(source), graph)
        facts = server.logical_export_facts(source)
        self.assertEqual(facts["name"], "wave_salute")
        self.assertEqual(facts["default"], "idle")
        self.assertEqual(facts["state_names"], ["idle", "wave", "salute"])
        self.assertEqual(facts["states"][1]["clip"], "wave_test")
        self.assertIn(("do_wave", "event", "trigger"), facts["params"])
        self.assertIn(("saluting", "bool", "boolean"), facts["params"])
        self.assertIn(("energy", "float", "number"), facts["params"])
        self.assertIn(("idle", "wave", "do_wave"), facts["edges"])
        self.assertIn(("wave", "idle", ""), facts["edges"])
        self.assertIn("has_exit_time = true", source)
        self.assertIn('ease = "smoothstep"', source)
        self.assertIn('require("anim_graph")', source)
        self.assertNotIn("pose_overrides", source)

    def test_pose_scale_and_clamp_warning(self) -> None:
        raw = {
            "name": "scaled",
            "default": "hold",
            "states": [{
                "name": "hold",
                "dict": "custom@wave",
                "clip": "hold",
                "speed": 12,
                "blend_in": 4,
                "pose_scale": 1.5,
                "ease": "ease_in",
                "loop": True,
                "duration": 1,
            }],
            "transitions": [],
        }
        source, warnings = server.export_luau(raw)
        self.assertTrue(any("speed" in item for item in warnings))
        self.assertTrue(any("blend_in" in item for item in warnings))
        self.assertIn("skel_root", source)
        self.assertIn("pose_scale = 1.5", source)
        self.assertIn('ease = "ease_in"', source)
        back = server.graph_from_export(source)
        self.assertEqual(back["states"][0]["speed"], 8)
        self.assertEqual(back["states"][0]["blend_in"], 1)
        self.assertEqual(back["states"][0]["pose_scale"], 1.5)

    def test_rejects_broken_graphs(self) -> None:
        with self.assertRaises(server.StudioError):
            server.export_luau({"states": []})
        with self.assertRaises(server.StudioError):
            server.export_luau({
                "states": [{"name": "a", "clip": "a"}],
                "transitions": [{"from": "missing", "to": "a"}],
            })
        with self.assertRaises(server.StudioError):
            server.export_luau({
                "states": [{"name": "a", "clip": "a"}, {"name": "b", "clip": "b"}],
                "transitions": [{"from": "a", "to": "b", "conditions": [{"param": "flag", "op": "??", "value": 1}]}],
                "params": [{"name": "flag", "type": "float"}],
            })

    def test_presets_normalize(self) -> None:
        payload = server.presets_payload()
        self.assertEqual([item["id"] for item in payload["presets"]], ["wave_salute", "locomotion"])
        loco, warnings = server.normalize_graph(server.PRESETS[1]["graph"])
        self.assertEqual(warnings, [])
        self.assertEqual(loco["default"], "idle")
        self.assertEqual(len(loco["transitions"]), 6)


class InspectTests(unittest.TestCase):
    def test_mrf_smoke_becomes_a_graph(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "vise_anim_smoke.mrf"
            mrf_v19.emit_smoke(path)
            report = server.inspect_mrf_bytes(path.read_bytes(), "vise_anim_smoke")
        self.assertTrue(report["valid"], report.get("errors"))
        self.assertEqual(report["version"], 19)
        self.assertEqual(report["leftover"], 0)
        names = [state["name"] for state in report["states"]]
        self.assertEqual(names, ["static_pose", "wave_test"])
        self.assertEqual(report["transitions"][0]["trigger"], "wave")
        self.assertEqual(report["graph"]["states"][1]["clip"], "wave_test")
        kinds = {item["name"]: item["param_type"] for item in report["signals"]}
        self.assertEqual(kinds["wave"], "event")
        source, _warnings = server.export_luau(report["graph"])
        self.assertIn('trigger = "wave"', source)
        self.assertEqual(server.graph_from_export(source)["states"][0]["dict"], "vise_anim_smoke")

    def test_mrf_rejects_rsc8(self) -> None:
        report = server.inspect_mrf_bytes(b"RSC8" + b"\x00" * 32)
        self.assertFalse(report["valid"])
        self.assertTrue(report["errors"])

    def test_zcd_reports_duration_tracks_and_bones(self) -> None:
        blob = zcd_write.compile_clips("custom@bone", [{
            "name": "idle",
            "fps": 30,
            "frames": 2,
            "tracks": [{
                "bone": "skel_r_hand",
                "kind": "boneRotation",
                "keyframes": [[0, 0, 0, 1], [0, 0, 0.1, 0.995]],
            }],
        }], 1)
        report = server.inspect_zcd_bytes(blob)
        self.assertTrue(report["valid"], report.get("errors"))
        self.assertEqual(report["dict_name"], "custom@bone")
        clip = report["clips"][0]
        self.assertEqual(clip["name"], "idle")
        self.assertEqual(clip["resource"], "pack:/idle.clip")
        self.assertGreater(clip["duration"], 0)
        hand = zcd_write.joaat("skel_r_hand")
        root = zcd_write.joaat("skel_root")
        self.assertEqual(set(clip["bone_ids"]), {hand, root})
        self.assertEqual(clip["track_count"], 2)
        self.assertTrue(clip["bone_ids_hex"][clip["bone_ids"].index(hand)].startswith("0x"))


class HttpTests(unittest.TestCase):
    def setUp(self) -> None:
        self.bridge = start_http(MockBridge)
        self.bridge.redirect = False  # type: ignore[attr-defined]
        port = self.bridge.server_address[1]
        self.studio = server.make_server("127.0.0.1", 0, f"http://127.0.0.1:{port}", token="studio-token")
        self.thread = threading.Thread(target=self.studio.serve_forever, daemon=True)
        self.thread.start()
        self.port = self.studio.server_address[1]

    def tearDown(self) -> None:
        stop_http(self.studio)
        stop_http(self.bridge)

    def test_page_and_header_gate(self) -> None:
        status, body = call(self.port, "GET", "/", studio=False)
        self.assertEqual(status, 200)
        self.assertIn(b"Anim Studio", body)
        self.assertNotIn(b"cdn.", body.lower())
        status, body = call(self.port, "POST", "/api/export-luau", {"states": []}, studio=False)
        self.assertEqual(status, 403)
        self.assertIn(b"X-Vise-Studio", body)

    def test_presets_export_and_round_trip_over_http(self) -> None:
        status, body = call(self.port, "GET", "/api/presets")
        self.assertEqual(status, 200)
        presets = json.loads(body)["presets"]
        self.assertEqual(presets[1]["title"], "Locomotion")
        status, body = call(self.port, "POST", "/api/export-luau", presets[0]["graph"])
        self.assertEqual(status, 200, body)
        payload = json.loads(body)
        self.assertIn('require("anim_graph")', payload["luau"])
        self.assertEqual(server.graph_from_export(payload["luau"])["name"], "wave_salute")

    def test_upload_mrf_and_zcd(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            mrf_path = Path(tmp) / "vise_anim_smoke.mrf"
            mrf_v19.emit_smoke(mrf_path)
            zcd_path = Path(tmp) / "custom@bone.zcd"
            zcd_path.write_bytes(zcd_write.compile_clips("custom@bone", [{
                "name": "idle",
                "fps": 30,
                "frames": 2,
                "tracks": [{"bone": "skel_root", "kind": "boneRotation", "keyframes": [[0, 0, 0, 1]]}],
            }], 1))
            status, body = call(
                self.port, "POST", "/api/inspect-mrf?dict=vise_anim_smoke",
                {"path": str(mrf_path)},
            )
            self.assertEqual(status, 200, body)
            report = json.loads(body)
            self.assertEqual(report["states"][0]["name"], "static_pose")
            boundary = "animstudioBOUNDARY"
            payload = (
                f"--{boundary}\r\n"
                f'Content-Disposition: form-data; name="file"; filename="custom@bone.zcd"\r\n'
                f"Content-Type: application/octet-stream\r\n\r\n"
            ).encode("ascii") + zcd_path.read_bytes() + f"\r\n--{boundary}--\r\n".encode("ascii")
            status, body = call(
                self.port, "POST", "/api/inspect-zcd",
                raw=payload,
                headers={"Content-Type": f"multipart/form-data; boundary={boundary}"},
            )
            self.assertEqual(status, 200, body)
            zcd = json.loads(body)
            self.assertEqual(zcd["dict_name"], "custom@bone")
            self.assertEqual(zcd["clips"][0]["track_count"], 1)
            self.assertEqual(zcd["clips"][0]["bone_ids"], [zcd_write.joaat("skel_root")])

    def test_bad_mrf_is_rejected(self) -> None:
        status, body = call(self.port, "POST", "/api/inspect-mrf", raw=b"not-a-move-file")
        self.assertEqual(status, 422)
        self.assertFalse(json.loads(body)["valid"])

    def test_live_proxy_and_token(self) -> None:
        status, body = call(self.port, "GET", "/api/live/status")
        self.assertEqual(status, 200, body)
        health = json.loads(body)
        self.assertTrue(health["reachable"])
        self.assertEqual(health["health"]["vise_version"], "test")
        self.assertTrue(health["devbridge"].startswith("http://127.0.0.1:"))
        status, body = call(self.port, "GET", "/api/live/scripts")
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["scripts"]["scripts"][0]["name"], "anim_graph_demo.luau")
        status, body = call(self.port, "POST", "/api/live/eval", {"code": "return 1 + 1", "timeout_ms": 500})
        self.assertEqual(status, 200, body)
        self.assertEqual(json.loads(body)["result"]["result"]["echo"], "return 1 + 1")
        hit = self.bridge.hits[-1]  # type: ignore[attr-defined]
        self.assertEqual(hit["path"], "/v1/eval")
        self.assertEqual(hit["authorization"], "Bearer studio-token")
        forwarded = json.loads(hit["body"].decode("utf-8"))
        self.assertEqual(forwarded["code"], "return 1 + 1")
        self.assertEqual(forwarded["timeout_ms"], 500)

    def test_sync_builds_blackboard_probe(self) -> None:
        graph, _warnings = server.normalize_graph(server.PRESETS[0]["graph"])
        status, body = call(self.port, "POST", "/api/live/sync", {"action": "read", "graph": graph})
        self.assertEqual(status, 200, body)
        hit = self.bridge.hits[-1]  # type: ignore[attr-defined]
        code = json.loads(hit["body"].decode("utf-8"))["code"]
        self.assertIn("PLAYER::PLAYER_PED_ID", code)
        self.assertIn("get_bool", code)
        self.assertIn("get_float", code)
        self.assertIn("is_playing", code)
        self.assertNotIn("http://", code)
        status, body = call(self.port, "POST", "/api/live/sync", {
            "action": "transition",
            "state": "wave",
            "clip_state": graph["states"][1],
        })
        self.assertEqual(status, 200, body)
        pushed = json.loads(self.bridge.hits[-1]["body"].decode("utf-8"))["code"]  # type: ignore[attr-defined]
        self.assertIn("request_transition", pushed)
        self.assertIn("vise.anim.play", pushed)
        self.assertIn("wave_test", pushed)


class RedirectTests(unittest.TestCase):
    def test_redirect_is_not_followed(self) -> None:
        bridge = start_http(MockBridge)
        bridge.redirect = True  # type: ignore[attr-defined]
        try:
            proxy = server.DevBridgeProxy(f"http://127.0.0.1:{bridge.server_address[1]}", timeout=0.8)
            report = proxy.status()
            self.assertFalse(report["reachable"])
            self.assertIn("redirect", report["error"])
            self.assertIn("example.com", report["error"])
            self.assertEqual(len(bridge.hits), 1)  # type: ignore[attr-defined]
        finally:
            stop_http(bridge)


class ValidatorTests(unittest.TestCase):
    def test_generated_modules_pass_strict_validator(self) -> None:
        files: dict[str, str] = {}
        for preset in server.PRESETS:
            source, _warnings = server.export_luau(preset["graph"])
            files[preset["id"] + ".luau"] = source
        wave, _warnings = server.normalize_graph(server.PRESETS[0]["graph"])
        files["probe.luau"] = server.build_read_luau(wave)
        files["push_float.luau"] = server.build_push_luau("float", "energy", 0.5)
        files["push_event.luau"] = server.build_push_luau("event", "do_wave")
        files["push_transition.luau"] = server.build_push_luau(
            "transition", "wave", state=wave["states"][1]
        )
        scaled, _warnings = server.export_luau({
            "name": "scaled",
            "states": [{
                "name": "hold", "dict": "custom@wave", "clip": "hold",
                "pose_scale": 1.25, "ease": "ease_out", "loop": True,
            }],
            "params": [
                {"name": "stance", "type": "int", "default": 1},
                {"name": "flag", "type": "hash", "default": 0},
            ],
            "transitions": [],
        })
        files["scaled.luau"] = scaled
        with tempfile.TemporaryDirectory() as tmp:
            paths = []
            for name, text in files.items():
                path = Path(tmp) / name
                path.write_text(text, encoding="utf-8", newline="\n")
                paths.append(str(path))
            proc = subprocess.run(
                [sys.executable, str(ROOT / "scripts" / "validate-luau-scripts.py"), *paths, "--strict", "--json"],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=False,
            )
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        report = json.loads(proc.stdout)
        self.assertTrue(report["passed"], report.get("diagnostics"))
        self.assertEqual(report["summary"]["errors"], 0)
        self.assertEqual(report["summary"]["warnings"], 0)


class PageTests(unittest.TestCase):
    def test_page_is_self_contained(self) -> None:
        text = (HERE / "index.html").read_text(encoding="utf-8")
        lowered = text.lower()
        for banned in ("cdn.", "unpkg", "googleapis", "jsdelivr", "fontshare"):
            self.assertNotIn(banned, lowered)
        self.assertNotRegex(text, r"<script[^>]+src=")
        self.assertNotRegex(text, r"<link[^>]+href=")
        for needle in ("Simulate", "Export Luau", "Wave / Salute", "Locomotion", "anim_graph", "Pose scale"):
            self.assertIn(needle, text)
        self.assertIn("requestAnimationFrame", text)
        self.assertIn("/api/live/eval", text)
        self.assertIn("/api/inspect-mrf", text)
        self.assertIn("/api/inspect-zcd", text)

    def test_sources_do_not_name_remote_models(self) -> None:
        pieces = ("ll" "m", "open" "ai", "chat" "gpt", "cl" "aude", "gp" "t-4", "gr" "ok")
        banned = re.compile(r"\b(" + "|".join(pieces) + r")\b", re.IGNORECASE)
        for name in ("server.py", "index.html", "test_anim_studio.py", "README.md"):
            text = (HERE / name).read_text(encoding="utf-8")
            self.assertIsNone(banned.search(text), name)


if __name__ == "__main__":
    unittest.main()
