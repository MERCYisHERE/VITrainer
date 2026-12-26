#!/usr/bin/env python3
"""VISE Anim Studio: local MoVE / clip editor and DevBridge proxy.

Serves a self-contained browser studio and a small JSON API. Binary `.mrf` and
`.zcd` inspection reuses ``scripts/stream-anim``. Luau export targets
``scripts/lib/anim_graph.luau``. Live calls go only to a loopback DevBridge.

    python tools/anim-studio/server.py
    python tools/anim-studio/server.py --port 7155 --devbridge http://127.0.0.1:7149 --open

Stock ``vise.ini`` listens on 19660. Pass that URL when the game uses the default port.
"""

from __future__ import annotations

import argparse
import base64
import json
import math
import os
import re
import sys
import threading
import urllib.error
import urllib.parse
import urllib.request
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any, Optional

ROOT = Path(__file__).resolve().parents[2]
STREAM_DIR = ROOT / "scripts" / "stream-anim"
INDEX_PATH = Path(__file__).resolve().with_name("index.html")
if str(STREAM_DIR) not in sys.path:
    sys.path.insert(0, str(STREAM_DIR))

import mrf_inspect  # noqa: E402
import mrf_v19  # noqa: E402
import zcd_inspect  # noqa: E402

DEFAULT_HOST = "127.0.0.1"
DEFAULT_PORT = 7155
DEFAULT_DEVBRIDGE = "http://127.0.0.1:7149"
STUDIO_HEADER = "X-Vise-Studio"
MAX_UPLOAD = 8 * 1024 * 1024
MAX_EVAL_BYTES = 256 * 1024
MAX_PROXY_BYTES = 1_000_000
IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*$")
PACK_CLIP_RE = re.compile(r"^pack:/(.+)\.clip$")
EASES = ("linear", "ease_in", "ease_out", "smoothstep", "ease_in_out")
OPS = ("==", "~=", "<", "<=", ">", ">=")
PARAM_ALIASES = {
    "bool": "bool",
    "boolean": "bool",
    "float": "float",
    "number": "float",
    "int": "int",
    "integer": "int",
    "hash": "hash",
    "event": "event",
    "trigger": "event",
    "request": "event",
}
LUAU_PARAM = {
    "bool": "boolean",
    "float": "number",
    "int": "number",
    "hash": "number",
    "event": "trigger",
}
SIGNAL_TO_PARAM = {
    "bool": "bool",
    "float": "float",
    "int": "int",
    "hash": "hash",
    "request": "event",
}


class StudioError(Exception):
    def __init__(self, message: str, status: int = 400) -> None:
        super().__init__(message)
        self.status = status


class LoopbackError(StudioError):
    def __init__(self, message: str) -> None:
        super().__init__(message, status=403)


def is_loopback_host(host: Optional[str]) -> bool:
    """True only for a literal loopback name. Hostnames are not resolved."""
    if not host:
        return False
    text = host.strip().lower()
    if text.startswith("[") and text.endswith("]"):
        text = text[1:-1]
    if text == "localhost":
        return True
    if "%" in text:
        text = text.split("%", 1)[0]
    try:
        import ipaddress

        addr = ipaddress.ip_address(text)
    except ValueError:
        return False
    if addr.is_loopback:
        return True
    mapped = getattr(addr, "ipv4_mapped", None)
    return bool(mapped is not None and mapped.is_loopback)


def is_loopback_url(url: str) -> bool:
    """True when ``url`` is http(s) to a literal loopback host, with no userinfo."""
    if not isinstance(url, str) or not url.strip():
        return False
    parsed = urllib.parse.urlparse(url.strip())
    if parsed.scheme not in ("http", "https"):
        return False
    if parsed.username is not None or parsed.password is not None:
        return False
    if parsed.hostname is None:
        return False
    return is_loopback_host(parsed.hostname)


def devbridge_origin(url: str) -> str:
    """Loopback origin only. Path, query, and userinfo are rejected."""
    if not is_loopback_url(url):
        raise LoopbackError(f"DevBridge URL is not loopback-only: {url!r}")
    parsed = urllib.parse.urlparse(url.strip())
    if parsed.path not in ("", "/") or parsed.params or parsed.query or parsed.fragment:
        raise LoopbackError("DevBridge URL must be an origin with no path or query")
    host = parsed.hostname or ""
    port = parsed.port
    if ":" in host and not host.startswith("["):
        host = f"[{host}]"
    if port is None:
        return f"{parsed.scheme}://{host}"
    return f"{parsed.scheme}://{host}:{port}"


def check_bind_host(host: str) -> None:
    if host.strip().lower() not in ("127.0.0.1", "localhost", "::1"):
        raise LoopbackError(f"Anim Studio binds loopback only, not {host!r}")


def _finite(value: Any, label: str) -> float:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise StudioError(f"{label} must be a number")
    number = float(value)
    if not math.isfinite(number):
        raise StudioError(f"{label} must be finite")
    return number


def _canon_num(value: float) -> int | float:
    if value == int(value) and abs(value) < 1e15:
        return int(value)
    return float(value)


def _lua_string(text: Any) -> str:
    raw = str(text)
    return '"' + (
        raw.replace("\\", "\\\\")
        .replace('"', '\\"')
        .replace("\n", "\\n")
        .replace("\r", "\\r")
        .replace("\t", "\\t")
        .replace("\0", "\\0")
    ) + '"'


def _lua_key(name: str) -> str:
    if IDENT_RE.match(name):
        return name
    return "[" + _lua_string(name) + "]"


def _lua_number(value: int | float) -> str:
    if isinstance(value, bool):
        raise StudioError("boolean is not a Luau number")
    if isinstance(value, int) and not isinstance(value, bool):
        return str(value)
    number = float(value)
    if number == int(number) and abs(number) < 1e15:
        return str(int(number))
    return format(number, ".8g")


def _as_bool(value: Any, default: bool = False) -> bool:
    if value is None:
        return default
    if isinstance(value, bool):
        return value
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return value != 0
    if isinstance(value, str):
        text = value.strip().lower()
        if text in ("true", "1", "yes"):
            return True
        if text in ("false", "0", "no", ""):
            return False
    raise StudioError(f"expected a boolean, got {value!r}")


def _param_type(raw: Any) -> str:
    if not isinstance(raw, str):
        raise StudioError("parameter type must be a string")
    kind = PARAM_ALIASES.get(raw.strip().lower())
    if kind is None:
        raise StudioError(f"unknown parameter type {raw!r}")
    return kind


def _default_for(kind: str, raw: Any) -> Any:
    if kind == "event":
        return None
    if kind == "bool":
        return _as_bool(raw, False)
    number = 0 if raw is None else _finite(raw, "parameter default")
    if kind == "int":
        if float(number) != int(number):
            raise StudioError("int parameter default must be an integer")
        return int(number)
    if kind == "hash":
        if isinstance(raw, str) and re.fullmatch(r"0[xX][0-9A-Fa-f]{1,8}", raw.strip()):
            return raw.strip().lower()
        if float(number) != int(number):
            raise StudioError("hash parameter default must be an integer")
        return int(number)
    return _canon_num(number)


def _state_clip(raw: dict[str, Any], fallback_dict: str) -> tuple[str, str]:
    clip = raw.get("clip")
    dict_name = raw.get("dict")
    if isinstance(clip, dict):
        dict_name = clip.get("dict", dict_name)
        clip = clip.get("name")
    if not isinstance(clip, str) or not clip.strip():
        raise StudioError("state clip name is required")
    if dict_name is None or dict_name == "":
        dict_name = fallback_dict
    if not isinstance(dict_name, str) or not dict_name.strip():
        raise StudioError("state clip dictionary is required")
    return dict_name.strip(), clip.strip()


def _clamp_unit(value: Any, label: str, fallback: float, warnings: list[str]) -> int | float:
    if value is None:
        return _canon_num(fallback)
    number = _finite(value, label)
    if number < 0 or number > 1:
        warnings.append(f"{label} {number} clamped to [0, 1]")
        number = min(1.0, max(0.0, number))
    return _canon_num(number)


def normalize_graph(raw: Any) -> tuple[dict[str, Any], list[str]]:
    """Return a canonical studio graph and a list of clamp warnings."""
    if not isinstance(raw, dict):
        raise StudioError("graph must be an object")
    warnings: list[str] = []
    name = raw.get("name") or "anim_graph"
    if not isinstance(name, str) or not name.strip():
        raise StudioError("graph name must be a string")
    name = name.strip()
    fallback_dict = raw.get("dict") if isinstance(raw.get("dict"), str) else ""
    if not fallback_dict:
        fallback_dict = "custom_dict"

    params_in = raw.get("params") or []
    if isinstance(params_in, dict):
        params_in = [
            {"name": key, **(value if isinstance(value, dict) else {"type": value})}
            for key, value in params_in.items()
        ]
    if not isinstance(params_in, list):
        raise StudioError("params must be a list or dictionary")
    params: list[dict[str, Any]] = []
    seen_params: set[str] = set()
    for item in params_in:
        if not isinstance(item, dict):
            raise StudioError("each parameter must be an object")
        pname = item.get("name")
        if not isinstance(pname, str) or not pname.strip():
            raise StudioError("parameter name is required")
        pname = pname.strip()
        if pname in seen_params:
            raise StudioError(f"duplicate parameter {pname!r}")
        seen_params.add(pname)
        kind = _param_type(str(item.get("type") or item.get("kind") or "float"))
        entry: dict[str, Any] = {"name": pname, "type": kind}
        if kind != "event":
            entry["default"] = _default_for(kind, item.get("default"))
        if isinstance(item.get("hash"), str) and re.fullmatch(r"0[xX][0-9A-Fa-f]{1,8}", item["hash"].strip()):
            entry["hash"] = item["hash"].strip().lower()
        params.append(entry)

    states_in = raw.get("states") or []
    if isinstance(states_in, dict):
        states_in = [
            {"name": key, **(value if isinstance(value, dict) else {})}
            for key, value in states_in.items()
        ]
    if not isinstance(states_in, list) or not states_in:
        raise StudioError("graph needs at least one state")
    states: list[dict[str, Any]] = []
    seen_states: set[str] = set()
    for index, item in enumerate(states_in):
        if not isinstance(item, dict):
            raise StudioError("each state must be an object")
        sname = item.get("name")
        if not isinstance(sname, str) or not sname.strip():
            raise StudioError("state name is required")
        sname = sname.strip()
        if sname in seen_states:
            raise StudioError(f"duplicate state {sname!r}")
        seen_states.add(sname)
        dict_name, clip_name = _state_clip(item, fallback_dict)
        speed_raw = item.get("speed", item.get("rate", 1))
        speed = _finite(speed_raw, f"state {sname} speed")
        if speed < 0.05 or speed > 8:
            warnings.append(f"state {sname} speed {speed} clamped to [0.05, 8]")
            speed = min(8.0, max(0.05, speed))
        duration = item.get("duration", 1)
        duration_n = _finite(duration, f"state {sname} duration")
        if duration_n <= 0:
            raise StudioError(f"state {sname} duration must be > 0")
        ease = item.get("ease") or "linear"
        if not isinstance(ease, str) or ease not in EASES:
            warnings.append(f"state {sname} ease {ease!r} replaced with linear")
            ease = "linear"
        scale = _finite(item.get("pose_scale", 1), f"state {sname} pose_scale")
        x = _canon_num(_finite(item.get("x", 80 + (index % 4) * 280), "x"))
        y = _canon_num(_finite(item.get("y", 150 + (index // 4) * 170), "y"))
        states.append({
            "name": sname,
            "x": x,
            "y": y,
            "dict": dict_name,
            "clip": clip_name,
            "speed": _canon_num(speed),
            "loop": _as_bool(item.get("loop"), False),
            "upper_body": _as_bool(item.get("upper_body"), False),
            "secondary": _as_bool(item.get("secondary"), False),
            "blend_in": _clamp_unit(item.get("blend_in"), f"state {sname} blend_in", 0.25, warnings),
            "blend_out": _clamp_unit(item.get("blend_out"), f"state {sname} blend_out", 0.25, warnings),
            "ease": ease,
            "pose_scale": _canon_num(scale),
            "duration": _canon_num(duration_n),
        })

    default = raw.get("default") or raw.get("entry")
    if not isinstance(default, str) or default not in seen_states:
        if default not in (None, ""):
            warnings.append(f"default state {default!r} is missing; using {states[0]['name']}")
        default = states[0]["name"]

    transitions_in = raw.get("transitions") or []
    if not isinstance(transitions_in, list):
        raise StudioError("transitions must be a list")
    transitions: list[dict[str, Any]] = []
    for index, item in enumerate(transitions_in):
        if not isinstance(item, dict):
            raise StudioError("each transition must be an object")
        src = item.get("from")
        dst = item.get("to")
        if not isinstance(src, str) or (src != "*" and src not in seen_states):
            raise StudioError(f"transition {index + 1} leaves unknown state {src!r}")
        if not isinstance(dst, str) or dst not in seen_states:
            raise StudioError(f"transition {index + 1} enters unknown state {dst!r}")
        if src == dst:
            warnings.append(f"transition {index + 1} is a self-edge and is dropped")
            continue
        conds_in = item.get("conditions", item.get("when")) or []
        if isinstance(conds_in, dict):
            conds_in = [conds_in]
        if not isinstance(conds_in, list):
            raise StudioError(f"transition {index + 1} conditions must be a list")
        conditions = []
        for cond in conds_in:
            if not isinstance(cond, dict):
                raise StudioError("condition must be an object")
            param = cond.get("param")
            if not isinstance(param, str) or not param.strip():
                raise StudioError("condition param is required")
            param = param.strip()
            if param not in seen_params:
                warnings.append(f"condition parameter {param!r} is not declared")
            op = cond.get("op") or "=="
            if not isinstance(op, str) or op not in OPS:
                raise StudioError(f"condition op {op!r} is not supported")
            declared = next((p for p in params if p["name"] == param), None)
            value = cond.get("value")
            if declared is not None and declared["type"] == "bool":
                value = _as_bool(value, False)
            elif declared is not None and declared["type"] in ("int", "hash"):
                number = _finite(value if value is not None else 0, "condition value")
                if float(number) != int(number):
                    raise StudioError("int condition value must be an integer")
                value = int(number)
            elif declared is not None and declared["type"] == "event":
                value = _as_bool(value, True)
            else:
                value = _canon_num(_finite(value if value is not None else 0, "condition value"))
            conditions.append({"param": param, "op": op, "value": value})
        trigger = item.get("trigger")
        if trigger is not None:
            if not isinstance(trigger, str) or not trigger.strip():
                raise StudioError("trigger must be a signal name")
            trigger = trigger.strip()
        interruptible = _as_bool(item.get("interruptible"), True)
        exit_raw = item.get("exit_time")
        exit_time = None
        if exit_raw is not None and exit_raw != "":
            exit_time = _clamp_unit(exit_raw, f"transition {index + 1} exit_time", 1, warnings)
        elif not interruptible:
            exit_time = 1
        priority = _canon_num(_finite(item.get("priority", 0), "priority"))
        edge: dict[str, Any] = {
            "from": src,
            "to": dst,
            "conditions": conditions,
            "blend": _clamp_unit(item.get("blend", item.get("blend_time")), f"transition {index + 1} blend", 0.25, warnings),
            "interruptible": interruptible,
            "priority": priority,
        }
        if trigger:
            edge["trigger"] = trigger
        if exit_time is not None:
            edge["exit_time"] = exit_time
        transitions.append(edge)

    graph: dict[str, Any] = {
        "name": name,
        "default": default,
        "dict": states[0]["dict"],
        "params": params,
        "states": states,
        "transitions": transitions,
    }
    layers = raw.get("layers")
    if isinstance(layers, list) and layers:
        graph["layers"] = layers
    return graph, warnings


def serialize_graph(raw: Any) -> str:
    graph, _warnings = normalize_graph(raw)
    return json.dumps(graph, indent=2, sort_keys=True) + "\n"


def deserialize_graph(text: str) -> dict[str, Any]:
    graph, _warnings = normalize_graph(json.loads(text))
    return graph


def _emit_param(param: dict[str, Any], pad: str) -> list[str]:
    kind = param["type"]
    lines = [f"{pad}-- kind={kind}"]
    if kind == "event":
        body = '{ type = "trigger" }'
    elif kind == "bool":
        flag = "true" if param.get("default") else "false"
        body = f'{{ type = "boolean", default = {flag} }}'
    else:
        body = f'{{ type = "{LUAU_PARAM[kind]}", default = {_lua_number(param.get("default") or 0)} }}'
    lines.append(f"{pad}{_lua_key(param['name'])} = {body},")
    return lines


def _emit_state(state: dict[str, Any], pad: str) -> list[str]:
    lines = [
        f"{pad}-- @x={_lua_number(state['x'])} @y={_lua_number(state['y'])}",
        f"{pad}{_lua_key(state['name'])} = {{",
        f"{pad}    clip = {{ dict = {_lua_string(state['dict'])}, name = {_lua_string(state['clip'])} }},",
        f"{pad}    loop = {'true' if state['loop'] else 'false'},",
        f"{pad}    rate = {_lua_number(state['speed'])},",
        f"{pad}    duration = {_lua_number(state['duration'])},",
        f"{pad}    blend_in = {_lua_number(state['blend_in'])},",
        f"{pad}    blend_out = {_lua_number(state['blend_out'])},",
        f"{pad}    ease = {_lua_string(state['ease'])},",
        f"{pad}    upper_body = {'true' if state['upper_body'] else 'false'},",
        f"{pad}    secondary = {'true' if state['secondary'] else 'false'},",
        f"{pad}    pose_scale = {_lua_number(state['pose_scale'])},",
    ]
    scale = state["pose_scale"]
    if not (isinstance(scale, (int, float)) and float(scale) == 1.0):
        lines.extend([
            f"{pad}    pose_overrides = {{",
            f"{pad}        skel_root = {{ scale = {_lua_number(scale)}, weight = 1 }},",
            f"{pad}    }},",
        ])
    lines.append(f"{pad}}},")
    return lines


def _emit_condition(cond: dict[str, Any], pad: str) -> str:
    value = cond["value"]
    if isinstance(value, bool):
        rendered = "true" if value else "false"
    elif isinstance(value, str):
        rendered = _lua_string(value)
    else:
        rendered = _lua_number(value)
    return (
        f"{pad}{{ param = {_lua_string(cond['param'])}, op = {_lua_string(cond['op'])}, "
        f"value = {rendered} }},"
    )


def _emit_transition(edge: dict[str, Any], pad: str) -> list[str]:
    lines = [
        f"{pad}{{",
        f"{pad}    from = {_lua_string(edge['from'])},",
        f"{pad}    to = {_lua_string(edge['to'])},",
    ]
    if edge.get("trigger"):
        lines.append(f"{pad}    trigger = {_lua_string(edge['trigger'])},")
    if edge.get("conditions"):
        lines.append(f"{pad}    when = {{")
        for cond in edge["conditions"]:
            lines.append(_emit_condition(cond, pad + "        "))
        lines.append(f"{pad}    }},")
    lines.append(f"{pad}    priority = {_lua_number(edge.get('priority') or 0)},")
    lines.append(f"{pad}    blend = {_lua_number(edge.get('blend') if edge.get('blend') is not None else 0.25)},")
    lines.append(f"{pad}    interruptible = {'true' if edge.get('interruptible', True) else 'false'},")
    if edge.get("exit_time") is not None:
        lines.append(f"{pad}    has_exit_time = true,")
        lines.append(f"{pad}    exit_time = {_lua_number(edge['exit_time'])},")
    lines.append(f"{pad}}},")
    return lines


def export_luau(raw: Any) -> tuple[str, list[str]]:
    """Render a studio graph as a strict ``anim_graph`` module."""
    graph, warnings = normalize_graph(raw)
    payload = json.dumps(graph, separators=(",", ":"), sort_keys=True)
    pad = "    "
    lines = [
        "--!strict",
        "-- VISE Anim Studio export.",
        "-- Requires scripts/lib/anim_graph.luau.",
        "-- Attach a ped and call graph:step(dt) from a tick callback.",
        "local AnimGraph = require(\"anim_graph\")",
        "",
        "local graph = AnimGraph.new({",
        f"{pad}name = {_lua_string(graph['name'])},",
        f"{pad}default = {_lua_string(graph['default'])},",
        f"{pad}params = {{",
    ]
    for param in graph["params"]:
        lines.extend(_emit_param(param, pad + pad))
    lines.append(f"{pad}}},")
    lines.append(f"{pad}states = {{")
    for state in graph["states"]:
        lines.extend(_emit_state(state, pad + pad))
    lines.append(f"{pad}}},")
    lines.append(f"{pad}transitions = {{")
    for edge in graph["transitions"]:
        lines.extend(_emit_transition(edge, pad + pad))
    lines.append(f"{pad}}},")
    lines.append("})")
    lines.append("")
    lines.append("return graph")
    lines.append("")
    lines.append(f"-- studio-graph {payload}")
    lines.append("")
    return "\n".join(lines), warnings


def graph_from_export(source: str) -> dict[str, Any]:
    """Read the canonical graph stored on the first studio-graph comment."""
    if not isinstance(source, str):
        raise StudioError("export source must be text")
    prefix = "-- studio-graph "
    for line in source.splitlines():
        if line.startswith(prefix):
            graph, _warnings = normalize_graph(json.loads(line[len(prefix):]))
            return graph
    raise StudioError("export has no studio-graph record")


def export_filename(graph: dict[str, Any]) -> str:
    stem = re.sub(r"[^A-Za-z0-9_]+", "_", graph.get("name") or "anim_graph").strip("_")
    return (stem or "anim_graph") + ".luau"


def _auto_layout(index: int) -> tuple[int, int]:
    return 90 + (index % 4) * 280, 150 + (index // 4) * 180


def _signals_from_report(report: dict[str, Any], scaffold: Optional[dict[str, Any]]) -> list[dict[str, Any]]:
    if scaffold and scaffold.get("signals"):
        out = []
        for item in scaffold["signals"]:
            kind = item.get("kind") or "float"
            name = item.get("name") or item.get("hash") or "signal"
            out.append({
                "name": str(name),
                "hash": item.get("hash"),
                "kind": kind,
                "type": item.get("type"),
                "param_type": SIGNAL_TO_PARAM.get(kind, "float"),
            })
        return out
    out = []
    for sig in report.get("sigs") or []:
        kind = mrf_v19.SIGNAL_KIND.get(sig.get("type"), f"type_{sig.get('type')}")
        name = mrf_v19.named(sig.get("hash") or 0) or f"sig_{int(sig.get('hash') or 0):08x}"
        out.append({
            "name": name,
            "hash": f"0x{int(sig['hash']) & 0xFFFFFFFF:08x}",
            "kind": kind,
            "type": sig.get("type"),
            "param_type": SIGNAL_TO_PARAM.get(kind, "float"),
        })
    return out


def graph_from_mrf_scaffold(scaffold: dict[str, Any], signals: list[dict[str, Any]]) -> dict[str, Any]:
    kind_by_name = {item["name"]: item for item in signals}
    params = []
    for name, spec in (scaffold.get("params") or {}).items():
        meta = kind_by_name.get(name) or {}
        kind = meta.get("param_type")
        if not kind:
            mapped = {"trigger": "event", "boolean": "bool", "number": "float"}.get(spec.get("type"), "float")
            kind = mapped
        entry: dict[str, Any] = {"name": name, "type": kind}
        if kind != "event" and isinstance(spec, dict) and "default" in spec:
            entry["default"] = spec.get("default")
        if meta.get("hash"):
            entry["hash"] = meta["hash"]
        params.append(entry)
    states = []
    source_states = scaffold.get("states") or {}
    if isinstance(source_states, dict):
        items = list(source_states.items())
    else:
        items = [(item.get("name"), item) for item in source_states]
    default = scaffold.get("default")
    for index, (key, state) in enumerate(items):
        clip = (state or {}).get("clip") or {}
        if isinstance(clip, str):
            clip = {"name": clip, "dict": scaffold.get("dict") or "custom_dict"}
        x, y = _auto_layout(index)
        clip_name = clip.get("name") or key
        states.append({
            "name": key,
            "x": x,
            "y": y,
            "dict": clip.get("dict") or scaffold.get("dict") or "custom_dict",
            "clip": clip_name,
            "speed": 1,
            "loop": key == default,
            "upper_body": False,
            "secondary": False,
            "blend_in": 0.25,
            "blend_out": 0.25,
            "ease": "linear",
            "pose_scale": 1,
            "duration": 1,
        })
    transitions = []
    for edge in scaffold.get("transitions") or []:
        item = {
            "from": edge.get("from"),
            "to": edge.get("to"),
            "conditions": [],
            "blend": 0.25,
            "interruptible": True,
            "priority": 0,
        }
        if edge.get("trigger"):
            item["trigger"] = edge["trigger"]
        transitions.append(item)
    graph: dict[str, Any] = {
        "name": scaffold.get("name") or "anim_graph",
        "default": default if default else (states[0]["name"] if states else None),
        "dict": scaffold.get("dict") or "custom_dict",
        "params": params,
        "states": states,
        "transitions": transitions,
    }
    if scaffold.get("layers"):
        graph["layers"] = scaffold["layers"]
    return graph


def inspect_mrf_bytes(data: bytes, dict_name: Optional[str] = None) -> dict[str, Any]:
    if not isinstance(data, (bytes, bytearray)) or not data:
        raise StudioError("empty .mrf payload")
    report = mrf_inspect.inspect_bytes(bytes(data), dict_name)
    if not report.get("valid"):
        return {
            "ok": False,
            "valid": False,
            "errors": report.get("errors") or ["invalid MoVE network"],
            "signals": [],
            "states": [],
            "clips": [],
            "transitions": [],
        }
    scaffold = report.get("scaffold")
    signals = _signals_from_report(report, scaffold if isinstance(scaffold, dict) else None)
    graph = None
    if isinstance(scaffold, dict) and scaffold.get("states"):
        try:
            graph, warnings = normalize_graph(graph_from_mrf_scaffold(scaffold, signals))
        except StudioError as exc:
            warnings = [str(exc)]
            graph = None
        else:
            warnings = warnings
    else:
        warnings = ["MoVE header is valid and the node stream has no state-machine scaffold"]
    states = graph["states"] if graph else []
    transitions = graph["transitions"] if graph else []
    clips = [{"dict": state["dict"], "name": state["clip"]} for state in states]
    return {
        "ok": True,
        "valid": True,
        "errors": [],
        "warnings": warnings,
        "version": report.get("version"),
        "name_hash": f"0x{int(report.get('name_hash') or 0) & 0xFFFFFFFF:08x}",
        "name": (scaffold or {}).get("name") if isinstance(scaffold, dict) else None,
        "sizeA": report.get("sizeA"),
        "sizeB": report.get("sizeB"),
        "node_bytes": report.get("node_bytes"),
        "leftover": report.get("leftover"),
        "signals": signals,
        "states": states,
        "clips": clips,
        "transitions": transitions,
        "graph": graph,
        "machines": (scaffold or {}).get("machines") if isinstance(scaffold, dict) else [],
    }


def _hex_u32(value: int) -> str:
    return f"0x{int(value) & 0xFFFFFFFF:08X}"


def _playable_clip_name(raw: str) -> str:
    """Clip name passed to ``vise.anim.play``. Dictionaries store ``pack:/name.clip``."""
    text = (raw or "").strip()
    match = PACK_CLIP_RE.match(text)
    if match and match.group(1):
        return match.group(1)
    return text


def inspect_zcd_bytes(data: bytes, raw: bool = False) -> dict[str, Any]:
    if not isinstance(data, (bytes, bytearray)) or not data:
        raise StudioError("empty .zcd payload")
    report = zcd_inspect.inspect_bytes(bytes(data), raw=raw)
    if not report.get("valid"):
        return {
            "ok": False,
            "valid": False,
            "errors": report.get("errors") or ["invalid clip dictionary"],
            "clips": [],
        }
    clips = []
    for clip in report.get("clips") or []:
        anims = []
        bones: list[dict[str, Any]] = []
        track_count = 0
        for anim in clip.get("anims") or []:
            tracks = []
            for track in anim.get("tracks") or []:
                bone = int(track.get("bone") or 0)
                kind = int(track.get("kind") or 0)
                fmt = int(track.get("format") or 0)
                entry = {
                    "bone": bone,
                    "bone_hex": _hex_u32(bone),
                    "kind": kind,
                    "kind_hex": _hex_u32(kind),
                    "format": fmt,
                }
                tracks.append(entry)
                bones.append(entry)
            track_count += len(tracks)
            anims.append({
                "name": anim.get("name") or "",
                "frames": anim.get("frames"),
                "duration": anim.get("duration"),
                "track_count": len(tracks),
                "bone_ids": [item["bone"] for item in tracks],
                "tracks": tracks,
            })
        stored = str(clip.get("name") or "")
        clips.append({
            "name": _playable_clip_name(stored),
            "resource": stored,
            "hash": clip.get("hash"),
            "hash_hex": _hex_u32(clip.get("hash") or 0),
            "dict_hash": clip.get("dict_hash"),
            "duration": clip.get("duration"),
            "track_count": track_count,
            "bone_ids": [item["bone"] for item in bones],
            "bone_ids_hex": [item["bone_hex"] for item in bones],
            "tracks": bones,
            "anims": anims,
        })
    return {
        "ok": True,
        "valid": True,
        "errors": [],
        "dict_name": report.get("dict_name") or "",
        "dict_hash": report.get("dict_hash"),
        "dict_hash_hex": _hex_u32(report.get("dict_hash") or 0),
        "bucket_count": report.get("bucket_count"),
        "clip_count": len(clips),
        "clips": clips,
    }


def _preset_wave() -> dict[str, Any]:
    return {
        "name": "wave_salute",
        "dict": "vise_anim_smoke",
        "default": "idle",
        "params": [
            {"name": "do_wave", "type": "event"},
            {"name": "saluting", "type": "bool", "default": False},
            {"name": "energy", "type": "float", "default": 0},
        ],
        "states": [
            {
                "name": "idle", "x": 80, "y": 180,
                "dict": "vise_anim_smoke", "clip": "static_pose",
                "speed": 1, "loop": True, "upper_body": False, "secondary": False,
                "blend_in": 0.25, "blend_out": 0.25, "ease": "linear",
                "pose_scale": 1, "duration": 1,
            },
            {
                "name": "wave", "x": 430, "y": 70,
                "dict": "vise_anim_smoke", "clip": "wave_test",
                "speed": 1, "loop": False, "upper_body": True, "secondary": True,
                "blend_in": 0.2, "blend_out": 0.25, "ease": "ease_out",
                "pose_scale": 1, "duration": 2,
            },
            {
                "name": "salute", "x": 430, "y": 310,
                "dict": "vise_anim_smoke", "clip": "salute_test",
                "speed": 0.6, "loop": True, "upper_body": True, "secondary": True,
                "blend_in": 0.3, "blend_out": 0.25, "ease": "smoothstep",
                "pose_scale": 1, "duration": 1.3,
            },
        ],
        "transitions": [
            {
                "from": "idle", "to": "wave", "trigger": "do_wave",
                "conditions": [], "blend": 0.2, "interruptible": True, "priority": 10,
            },
            {
                "from": "wave", "to": "idle",
                "conditions": [], "blend": 0.25, "interruptible": False,
                "priority": 0, "exit_time": 0.95,
            },
            {
                "from": "*", "to": "salute",
                "conditions": [
                    {"param": "saluting", "op": "==", "value": True},
                    {"param": "energy", "op": ">=", "value": 0.5},
                ],
                "blend": 0.3, "interruptible": True, "priority": 20,
            },
            {
                "from": "salute", "to": "idle",
                "conditions": [{"param": "saluting", "op": "==", "value": False}],
                "blend": 0.25, "interruptible": True, "priority": 0,
            },
        ],
    }


def _preset_locomotion() -> dict[str, Any]:
    return {
        "name": "locomotion",
        "dict": "custom@loco",
        "default": "idle",
        "params": [
            {"name": "move", "type": "float", "default": 0},
            {"name": "sprint", "type": "bool", "default": False},
            {"name": "act", "type": "event"},
        ],
        "states": [
            {
                "name": "idle", "x": 70, "y": 190,
                "dict": "custom@loco", "clip": "idle",
                "speed": 1, "loop": True, "duration": 1.2,
                "blend_in": 0.2, "blend_out": 0.2, "ease": "linear",
                "upper_body": False, "secondary": False, "pose_scale": 1,
            },
            {
                "name": "walk", "x": 390, "y": 190,
                "dict": "custom@loco", "clip": "walk",
                "speed": 1, "loop": True, "duration": 0.9,
                "blend_in": 0.2, "blend_out": 0.15, "ease": "ease_in_out",
                "upper_body": False, "secondary": False, "pose_scale": 1,
            },
            {
                "name": "run", "x": 710, "y": 70,
                "dict": "custom@loco", "clip": "run",
                "speed": 1, "loop": True, "duration": 0.6,
                "blend_in": 0.15, "blend_out": 0.15, "ease": "ease_out",
                "upper_body": False, "secondary": False, "pose_scale": 1,
            },
            {
                "name": "action", "x": 710, "y": 320,
                "dict": "custom@loco", "clip": "action",
                "speed": 1, "loop": False, "duration": 1.1,
                "blend_in": 0.1, "blend_out": 0.2, "ease": "ease_in",
                "upper_body": True, "secondary": True, "pose_scale": 1,
            },
        ],
        "transitions": [
            {
                "from": "idle", "to": "walk",
                "conditions": [{"param": "move", "op": ">=", "value": 0.15}],
                "blend": 0.2, "interruptible": True, "priority": 0,
            },
            {
                "from": "walk", "to": "idle",
                "conditions": [{"param": "move", "op": "<", "value": 0.15}],
                "blend": 0.2, "interruptible": True, "priority": 0,
            },
            {
                "from": "walk", "to": "run",
                "conditions": [
                    {"param": "sprint", "op": "==", "value": True},
                    {"param": "move", "op": ">=", "value": 0.6},
                ],
                "blend": 0.15, "interruptible": True, "priority": 5,
            },
            {
                "from": "run", "to": "walk",
                "conditions": [{"param": "sprint", "op": "==", "value": False}],
                "blend": 0.15, "interruptible": True, "priority": 0,
            },
            {
                "from": "*", "to": "action", "trigger": "act",
                "conditions": [], "blend": 0.1, "interruptible": True, "priority": 20,
            },
            {
                "from": "action", "to": "idle",
                "conditions": [], "blend": 0.2, "interruptible": False,
                "priority": 0, "exit_time": 0.9,
            },
        ],
    }


PRESETS: list[dict[str, Any]] = [
    {
        "id": "wave_salute",
        "title": "Wave / Salute",
        "summary": "Idle, upper-body wave, and salute. Wave is an event. Salute needs the saluting flag and energy.",
        "graph": _preset_wave(),
    },
    {
        "id": "locomotion",
        "title": "Locomotion",
        "summary": "Idle, walk, and run on move and sprint, plus an action event that waits out its clip.",
        "graph": _preset_locomotion(),
    },
]


def presets_payload() -> dict[str, Any]:
    items = []
    for preset in PRESETS:
        graph, _warnings = normalize_graph(preset["graph"])
        items.append({
            "id": preset["id"],
            "title": preset["title"],
            "summary": preset["summary"],
            "graph": graph,
        })
    return {"ok": True, "presets": items}


def build_read_luau(graph: dict[str, Any]) -> str:
    """Luau that reads ped blackboard signals and which state clips are playing."""
    normal, _warnings = normalize_graph(graph)
    lines = [
        "local ok_ped, ped = pcall(vise.native.call, \"PLAYER::PLAYER_PED_ID\", \"->h\")",
        "if not ok_ped or ped == nil then",
        "    return { ok = false, error = \"no player ped\" }",
        "end",
        "local api = vise.anim",
        "local board = api.graph",
        "local signals = {}",
        "local playing = {}",
    ]
    getters = {"bool": "get_bool", "float": "get_float", "int": "get_int", "hash": "get_hash"}
    for param in normal["params"]:
        getter = getters.get(param["type"])
        if getter is None:
            continue
        key = _lua_string(param["name"])
        lines.extend([
            "do",
            f"    local ok_value, value = pcall(board.{getter}, ped, {key})",
            f"    signals[{key}] = {{ ok = ok_value, value = value, type = {_lua_string(param['type'])} }}",
            "end",
        ])
    for state in normal["states"]:
        key = _lua_string(state["name"])
        lines.extend([
            "do",
            "    local ok_play, value = pcall(api.is_playing, ped, "
            f"{_lua_string(state['dict'])}, {_lua_string(state['clip'])})",
            f"    playing[{key}] = ok_play and value == true",
            "end",
        ])
    lines.append("return { ok = true, signals = signals, playing = playing }")
    return "\n".join(lines) + "\n"


def build_push_luau(kind: str, name: str, value: Any = None, state: Optional[dict[str, Any]] = None) -> str:
    """Luau that writes one blackboard signal, event, or test transition."""
    if not isinstance(name, str) or not name.strip():
        raise StudioError("signal name is required")
    kind_n = _param_type(kind) if kind != "transition" else "transition"
    key = _lua_string(name.strip())
    lines = [
        "local ok_ped, ped = pcall(vise.native.call, \"PLAYER::PLAYER_PED_ID\", \"->h\")",
        "if not ok_ped or ped == nil then",
        "    return { ok = false, error = \"no player ped\" }",
        "end",
        "local board = vise.anim.graph",
    ]
    if kind_n == "bool":
        flag = "true" if _as_bool(value, False) else "false"
        lines.append(f"local wrote = board.set_bool(ped, {key}, {flag})")
        lines.append("return { ok = wrote == true, wrote = wrote == true }")
    elif kind_n == "float":
        lines.append(f"local wrote = board.set_float(ped, {key}, {_lua_number(_canon_num(_finite(value, 'value')))})")
        lines.append("return { ok = wrote == true, wrote = wrote == true }")
    elif kind_n == "int":
        number = _finite(value if value is not None else 0, "value")
        if float(number) != int(number):
            raise StudioError("int value must be an integer")
        lines.append(f"local wrote = board.set_int(ped, {key}, {int(number)})")
        lines.append("return { ok = wrote == true, wrote = wrote == true }")
    elif kind_n == "hash":
        if isinstance(value, str):
            rendered = _lua_string(value)
        else:
            rendered = str(int(_finite(value if value is not None else 0, "value")))
        lines.append(f"local wrote = board.set_hash(ped, {key}, {rendered})")
        lines.append("return { ok = wrote == true, wrote = wrote == true }")
    elif kind_n == "event":
        lines.append(f"local signaled = board.send_signal(ped, {key})")
        lines.append(f"local triggered = board.trigger_event(ped, {key})")
        lines.append("return { ok = true, signal = signaled == true, event = triggered == true }")
    elif kind_n == "transition":
        lines.append(f"local moved = board.request_transition(ped, {key}, true)")
        play_status = "nil"
        if isinstance(state, dict) and state.get("dict") and state.get("clip"):
            opts = [
                f"blend_in = {_lua_number(_canon_num(_finite(state.get('blend_in', 0.25), 'blend_in')))}",
                f"blend_out = {_lua_number(_canon_num(_finite(state.get('blend_out', 0.25), 'blend_out')))}",
                f"rate = {_lua_number(_canon_num(_finite(state.get('speed', state.get('rate', 1)), 'speed')))}",
                f"loop = {'true' if _as_bool(state.get('loop'), False) else 'false'}",
                f"upper_body = {'true' if _as_bool(state.get('upper_body'), False) else 'false'}",
                f"secondary = {'true' if _as_bool(state.get('secondary'), False) else 'false'}",
            ]
            lines.append("local ok_play, result = pcall(vise.anim.play, ped, "
                         f"{_lua_string(state['dict'])}, {_lua_string(state['clip'])}, {{ {', '.join(opts)} }})")
            lines.append("local play_status = nil")
            lines.append("if ok_play and type(result) == \"table\" then")
            lines.append("    play_status = result.status")
            lines.append("end")
            play_status = "play_status"
        lines.append(f"return {{ ok = true, transition = moved == true, play_status = {play_status} }}")
    else:
        raise StudioError(f"unsupported live action {kind!r}")
    return "\n".join(lines) + "\n"


class _RefuseRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):  # noqa: ANN001
        raise LoopbackError(f"refusing DevBridge redirect ({code}) to {newurl}")


class _NoEnvProxy(urllib.request.ProxyHandler):
    """Installed proxy handler with an empty map, so environment proxies are ignored.

    ``ProxyHandler({})`` defines no protocol methods, and ``OpenerDirector``
    drops a handler that has none. A pass-through request hook keeps this
    instance on the opener without forwarding anywhere.
    """

    def __init__(self) -> None:
        super().__init__({})

    def http_request(self, request):  # noqa: ANN001
        return request

    def https_request(self, request):  # noqa: ANN001
        return request


class DevBridgeProxy:
    """Loopback-only client for the real DevBridge routes."""

    def __init__(self, base_url: str, token: str = "", timeout: float = 2.5) -> None:
        self.origin = devbridge_origin(base_url)
        self.token = (token or "").strip()
        self.timeout = max(0.4, float(timeout))
        self.opener = urllib.request.build_opener(
            _NoEnvProxy(),
            _RefuseRedirect(),
        )

    def _ensure(self) -> None:
        self.origin = devbridge_origin(self.origin)

    def _request(self, method: str, path: str, body: Optional[dict[str, Any]] = None, timeout: Optional[float] = None) -> tuple[int, Any]:
        self._ensure()
        if path not in ("/v1/health", "/v1/eval", "/v1/scripts"):
            raise LoopbackError(f"DevBridge path is not allowed: {path}")
        url = self.origin + path
        if not is_loopback_url(url):
            raise LoopbackError("refusing non-loopback DevBridge request")
        data = None
        headers = {"Accept": "application/json", "User-Agent": "vise-anim-studio"}
        if self.token:
            headers["Authorization"] = f"Bearer {self.token}"
        if body is not None:
            data = json.dumps(body, separators=(",", ":")).encode("utf-8")
            headers["Content-Type"] = "application/json; charset=utf-8"
        req = urllib.request.Request(url, data=data, headers=headers, method=method)
        try:
            with self.opener.open(req, timeout=self.timeout if timeout is None else timeout) as resp:
                status = int(resp.getcode() or 200)
                raw = resp.read(MAX_PROXY_BYTES + 1)
        except LoopbackError:
            raise
        except urllib.error.HTTPError as exc:
            raw = exc.read(MAX_PROXY_BYTES + 1) if exc.fp is not None else b""
            status = int(exc.code)
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            raise StudioError(f"DevBridge unreachable at {self.origin}: {exc}", status=502) from exc
        if len(raw) > MAX_PROXY_BYTES:
            raise StudioError("DevBridge response is too large", status=502)
        if not raw:
            return status, {}
        try:
            parsed = json.loads(raw.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise StudioError(f"DevBridge returned non-JSON ({status})", status=502) from exc
        return status, parsed

    def status(self) -> dict[str, Any]:
        try:
            http_status, payload = self._request("GET", "/v1/health", timeout=min(self.timeout, 1.5))
        except StudioError as exc:
            return {"ok": False, "reachable": False, "devbridge": self.origin, "error": str(exc)}
        if not isinstance(payload, dict):
            payload = {"data": payload}
        reachable = 200 <= http_status < 300
        return {
            "ok": reachable,
            "reachable": reachable,
            "devbridge": self.origin,
            "http_status": http_status,
            "health": payload,
        }

    def scripts(self) -> dict[str, Any]:
        http_status, payload = self._request("GET", "/v1/scripts")
        return {"ok": 200 <= http_status < 300, "http_status": http_status, "devbridge": self.origin, "scripts": payload}

    def eval(self, code: str, timeout_ms: int = 2000) -> dict[str, Any]:
        if not isinstance(code, str) or not code.strip():
            raise StudioError("Luau code must be a non-empty string")
        if "\0" in code:
            raise StudioError("Luau code must not contain null bytes")
        if len(code.encode("utf-8")) > MAX_EVAL_BYTES:
            raise StudioError("Luau code exceeds the studio limit")
        timeout_ms = max(50, min(10000, int(timeout_ms)))
        http_status, payload = self._request(
            "POST",
            "/v1/eval",
            {"code": code, "timeout_ms": timeout_ms},
            timeout=max(self.timeout, timeout_ms / 1000.0 + 1.0),
        )
        return {
            "ok": 200 <= http_status < 300,
            "http_status": http_status,
            "devbridge": self.origin,
            "result": payload,
        }


def _read_local(path_text: str, suffixes: tuple[str, ...]) -> bytes:
    if not isinstance(path_text, str) or not path_text.strip():
        raise StudioError("path is required")
    if "\0" in path_text:
        raise StudioError("path is invalid")
    path = Path(path_text.strip())
    if path.suffix.lower() not in suffixes:
        raise StudioError(f"path must end with {' or '.join(suffixes)}")
    try:
        resolved = path.resolve(strict=True)
    except OSError as exc:
        raise StudioError(f"cannot read {path_text}: {exc}") from exc
    if not resolved.is_file():
        raise StudioError("path is not a file")
    size = resolved.stat().st_size
    if size > MAX_UPLOAD:
        raise StudioError("file is larger than 8 MiB")
    return resolved.read_bytes()


def _decode_b64(text: str) -> bytes:
    if not isinstance(text, str) or not text.strip():
        raise StudioError("data_base64 is empty")
    try:
        data = base64.b64decode(text, validate=True)
    except (ValueError, base64.binascii.Error) as exc:
        raise StudioError(f"data_base64 is not valid base64: {exc}") from exc
    if len(data) > MAX_UPLOAD:
        raise StudioError("upload is larger than 8 MiB")
    if not data:
        raise StudioError("upload is empty")
    return data


_BOUNDARY_RE = re.compile(r"boundary=([^;]+)", re.IGNORECASE)
_DISP_RE = re.compile(r'(\w+)="([^"]*)"')


def parse_multipart(body: bytes, content_type: str) -> list[dict[str, Any]]:
    match = _BOUNDARY_RE.search(content_type or "")
    if not match:
        raise StudioError("multipart body is missing a boundary")
    boundary = match.group(1).strip().strip('"')
    if not boundary:
        raise StudioError("multipart boundary is empty")
    delim = b"--" + boundary.encode("utf-8", "replace")
    parts: list[dict[str, Any]] = []
    for chunk in body.split(delim):
        if not chunk or chunk == b"--" or chunk.startswith(b"--"):
            continue
        chunk = chunk.strip(b"\r\n")
        if chunk.endswith(b"--"):
            chunk = chunk[:-2].rstrip(b"\r\n")
        header_blob, sep, data = chunk.partition(b"\r\n\r\n")
        if not sep:
            continue
        if data.endswith(b"\r\n"):
            data = data[:-2]
        headers: dict[str, str] = {}
        for line in header_blob.split(b"\r\n"):
            if b":" not in line:
                continue
            key, value = line.split(b":", 1)
            headers[key.decode("utf-8", "replace").lower().strip()] = value.decode("utf-8", "replace").strip()
        name = None
        filename = None
        for attr in _DISP_RE.finditer(headers.get("content-disposition", "")):
            if attr.group(1) == "name":
                name = attr.group(2)
            elif attr.group(1) == "filename":
                filename = attr.group(2)
        parts.append({"name": name, "filename": filename, "data": data, "headers": headers})
    return parts


def bytes_from_request(content_type: str, body: bytes, suffixes: tuple[str, ...]) -> bytes:
    if len(body) > MAX_UPLOAD:
        raise StudioError("upload is larger than 8 MiB")
    ctype = (content_type or "").split(";")[0].strip().lower()
    if "multipart/form-data" in (content_type or "").lower():
        parts = parse_multipart(body, content_type)
        for part in parts:
            if part.get("filename") or part.get("name") in ("file", "mrf", "zcd"):
                data = part.get("data") or b""
                if not data:
                    raise StudioError("uploaded file is empty")
                return bytes(data)
        raise StudioError("multipart body has no file field")
    if ctype in ("application/json", "text/json") or (body[:1:] == b"{"):
        try:
            obj = json.loads(body.decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            raise StudioError(f"JSON body is invalid: {exc}") from exc
        if not isinstance(obj, dict):
            raise StudioError("JSON body must be an object")
        if obj.get("path"):
            return _read_local(str(obj["path"]), suffixes)
        if obj.get("data_base64"):
            return _decode_b64(str(obj["data_base64"]))
        raise StudioError("JSON body needs path or data_base64")
    if not body:
        raise StudioError("empty body")
    return body


def logical_export_facts(source: str) -> dict[str, Any]:
    """Pull the executable graph facts back out of an export (not the comment)."""
    code = "\n".join(line for line in source.splitlines() if not line.startswith("-- studio-graph "))
    if 'require("anim_graph")' not in code:
        raise StudioError("export does not require anim_graph")
    name = re.search(r"\bname = \"((?:\\.|[^\"\\])*)\"", code)
    default = re.search(r"\bdefault = \"((?:\\.|[^\"\\])*)\"", code)
    states = re.findall(
        r"-- @x=(-?\d+(?:\.\d+)?) @y=(-?\d+(?:\.\d+)?)\s*\n\s*"
        r"(?:([A-Za-z_][A-Za-z0-9_]*)|\[\"((?:\\.|[^\"\\])*)\"\]) = \{\s*\n\s*"
        r"clip = \{ dict = \"((?:\\.|[^\"\\])*)\", name = \"((?:\\.|[^\"\\])*)\" \}",
        code,
    )
    params = re.findall(
        r"-- kind=([A-Za-z_]+)\s*\n\s*"
        r"(?:([A-Za-z_][A-Za-z0-9_]*)|\[\"((?:\\.|[^\"\\])*)\"\]) = \{ type = \"([A-Za-z_]+)\"",
        code,
    )
    edges = re.findall(
        r"from = \"((?:\\.|[^\"\\])*)\",\s*to = \"((?:\\.|[^\"\\])*)\""
        r"(?:,\s*trigger = \"((?:\\.|[^\"\\])*)\")?",
        code,
    )
    parsed_states = []
    for x, y, bare, quoted, dict_name, clip in states:
        parsed_states.append({
            "name": bare or quoted,
            "dict": dict_name,
            "clip": clip,
            "x": x,
            "y": y,
        })
    return {
        "name": name.group(1) if name else "",
        "default": default.group(1) if default else "",
        "states": parsed_states,
        "state_names": [item["name"] for item in parsed_states],
        "params": [(bare or quoted, kind, luau) for kind, bare, quoted, luau in params],
        "edges": [(src, dst, trigger or "") for src, dst, trigger in edges],
    }


def make_handler(proxy: DevBridgeProxy, index_path: Path = INDEX_PATH) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, fmt: str, *args: Any) -> None:
            return

        def _body(self) -> bytes:
            length = int(self.headers.get("Content-Length", "0") or "0")
            if length < 0 or length > MAX_UPLOAD:
                raise StudioError("body is larger than 8 MiB")
            if length == 0:
                return b""
            return self.rfile.read(length)

        def _send(self, payload: Any, status: int = 200, content_type: str = "application/json; charset=utf-8") -> None:
            if not isinstance(payload, (bytes, bytearray)):
                data = json.dumps(payload).encode("utf-8")
            else:
                data = bytes(payload)
            self.send_response(status)
            self.send_header("Content-Type", content_type)
            self.send_header("Content-Length", str(len(data)))
            self.send_header("Cache-Control", "no-store")
            self.send_header("X-Content-Type-Options", "nosniff")
            self.end_headers()
            self.wfile.write(data)

        def _studio_header(self) -> bool:
            if self.headers.get(STUDIO_HEADER) != "1":
                self._send({"ok": False, "error": "missing X-Vise-Studio header"}, 403)
                return False
            return True

        def _guard(self, fn) -> None:  # noqa: ANN001
            try:
                fn()
            except StudioError as exc:
                self._send({"ok": False, "error": str(exc)}, exc.status)
            except (json.JSONDecodeError, ValueError) as exc:
                self._send({"ok": False, "error": str(exc)}, 400)

        def do_GET(self) -> None:  # noqa: N802
            path = urllib.parse.urlparse(self.path).path
            if path in ("/", "/index.html"):
                self._guard(self._index)
                return
            if not self._studio_header():
                return
            if path == "/api/live/status":
                self._guard(lambda: self._send(proxy.status()))
                return
            if path == "/api/live/scripts":
                self._guard(self._scripts)
                return
            if path == "/api/presets":
                self._guard(lambda: self._send(presets_payload()))
                return
            self._send({"ok": False, "error": "not found"}, 404)

        def do_POST(self) -> None:  # noqa: N802
            if not self._studio_header():
                return
            path = urllib.parse.urlparse(self.path).path
            routes = {
                "/api/inspect-mrf": self._inspect_mrf,
                "/api/inspect-zcd": self._inspect_zcd,
                "/api/export-luau": self._export,
                "/api/live/eval": self._eval,
                "/api/live/sync": self._sync,
            }
            fn = routes.get(path)
            if fn is None:
                self._send({"ok": False, "error": "not found"}, 404)
                return
            self._guard(fn)

        def _index(self) -> None:
            if not index_path.is_file():
                raise StudioError("index.html is missing", status=500)
            data = index_path.read_bytes()
            self._send(data, 200, "text/html; charset=utf-8")

        def _inspect_mrf(self) -> None:
            data = bytes_from_request(self.headers.get("Content-Type", ""), self._body(), (".mrf",))
            dict_name = urllib.parse.parse_qs(urllib.parse.urlparse(self.path).query).get("dict", [None])[0]
            report = inspect_mrf_bytes(data, dict_name)
            self._send(report, 200 if report.get("valid") else 422)

        def _inspect_zcd(self) -> None:
            data = bytes_from_request(self.headers.get("Content-Type", ""), self._body(), (".zcd",))
            report = inspect_zcd_bytes(data)
            self._send(report, 200 if report.get("valid") else 422)

        def _export(self) -> None:
            obj = json.loads(self._body().decode("utf-8"))
            graph_in = obj.get("graph") if isinstance(obj, dict) and "graph" in obj else obj
            source, warnings = export_luau(graph_in)
            graph, _again = normalize_graph(graph_in)
            self._send({
                "ok": True,
                "warnings": warnings,
                "filename": export_filename(graph),
                "luau": source,
            })

        def _eval(self) -> None:
            obj = json.loads(self._body().decode("utf-8"))
            if not isinstance(obj, dict):
                raise StudioError("eval body must be an object")
            result = proxy.eval(str(obj.get("code") or ""), int(obj.get("timeout_ms") or 2000))
            self._send(result, 200 if result.get("ok") else int(result.get("http_status") or 502))

        def _scripts(self) -> None:
            try:
                payload = proxy.scripts()
            except StudioError as exc:
                self._send({"ok": False, "reachable": False, "devbridge": proxy.origin, "error": str(exc)}, 200)
                return
            self._send(payload, 200 if payload.get("ok") else int(payload.get("http_status") or 502))

        def _sync(self) -> None:
            obj = json.loads(self._body().decode("utf-8"))
            if not isinstance(obj, dict):
                raise StudioError("sync body must be an object")
            action = obj.get("action") or "read"
            if action == "read":
                code = build_read_luau(obj.get("graph") or {})
            elif action == "set":
                code = build_push_luau(str(obj.get("type") or ""), str(obj.get("name") or ""), obj.get("value"))
            elif action == "event":
                code = build_push_luau("event", str(obj.get("name") or ""))
            elif action == "transition":
                code = build_push_luau("transition", str(obj.get("state") or obj.get("name") or ""), state=obj.get("clip_state"))
            else:
                raise StudioError(f"unknown sync action {action!r}")
            result = proxy.eval(code, int(obj.get("timeout_ms") or 2000))
            result["action"] = action
            self._send(result, 200 if result.get("ok") else int(result.get("http_status") or 502))

    return Handler


def make_server(host: str, port: int, devbridge: str, token: str = "", index_path: Path = INDEX_PATH) -> ThreadingHTTPServer:
    check_bind_host(host)
    if port < 0 or port > 65535:
        raise StudioError("port is out of range")
    proxy = DevBridgeProxy(devbridge, token)
    handler = make_handler(proxy, index_path)
    try:
        httpd = ThreadingHTTPServer((host, port), handler)
    except OSError as exc:
        raise StudioError(f"cannot bind {host}:{port}: {exc}") from exc
    httpd.proxy = proxy  # type: ignore[attr-defined]
    return httpd


def serve(host: str = DEFAULT_HOST, port: int = DEFAULT_PORT, devbridge: str = DEFAULT_DEVBRIDGE, token: str = "", open_browser: bool = False) -> None:
    httpd = make_server(host, port, devbridge, token)
    bound_host, bound_port = httpd.server_address[:2]
    url = f"http://{bound_host}:{bound_port}"
    print(f"VISE Anim Studio  {url}")
    print(f"DevBridge         {httpd.proxy.origin}")  # type: ignore[attr-defined]
    if open_browser:
        threading.Timer(0.3, lambda: webbrowser.open(url)).start()
    try:
        httpd.serve_forever()
    except KeyboardInterrupt:
        print("\nstopped")
    finally:
        httpd.server_close()


def main(argv: Optional[list[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="VISE Anim Studio local server")
    parser.add_argument("--host", default=DEFAULT_HOST, help="loopback bind address (default 127.0.0.1)")
    parser.add_argument("--port", type=int, default=DEFAULT_PORT, help=f"listen port (default {DEFAULT_PORT})")
    parser.add_argument("--devbridge", default=os.environ.get("VISE_DEV_BRIDGE_URL", DEFAULT_DEVBRIDGE),
                        help=f"DevBridge origin (default {DEFAULT_DEVBRIDGE})")
    parser.add_argument("--token", default=os.environ.get("VISE_DEV_BRIDGE_TOKEN", ""),
                        help="optional DevBridge bearer token")
    parser.add_argument("--open", action="store_true", help="open the studio in a browser")
    args = parser.parse_args(argv)
    try:
        serve(args.host, args.port, args.devbridge, args.token, args.open)
    except StudioError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
