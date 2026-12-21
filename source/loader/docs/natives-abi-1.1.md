# Natives & Interface Invocation — C ABI 1.1 Specification

Status: **Implemented in C ABI 1.1** (`VISE_ABI_MAJOR = 1`, `VISE_ABI_MINOR = 1` in `sdk/include/vise.h`, with C++20 helpers in `sdk/include/vise.hpp` and host dispatch in `core/src/offline_core.cpp`).

The core dispatch registry, JOAAT hash helper, and external native-map JSON parser are implemented in `core/include/vise/native_registry.hpp` and `core/src/native_registry.cpp` and wired directly into `vise::offline::Core` via `set_native_registry(...)`.

---

## 1. Versioning & Compatibility

ABI 1.1 is a strictly append-only minor revision of `vise_host_api_v1`:

- `VISE_ABI_MAJOR` remains `1`.
- `VISE_ABI_MINOR` advances from `0` to `1`.
- Existing 1.0 fields (`size`, `abi_major`, `abi_minor`, `ctx`, `log`, `register_tick`, `unregister_tick`, `query_capability`, `register_ui`, `unregister_ui`) keep their exact offsets, signatures, and semantics.
- New function pointers are appended strictly after `unregister_ui`.

Compatibility follows the rules in [docs/abi.md](abi.md):

- **1.0 plugin on a 1.1 host:** compatible. `host->abi_minor >= 0` and `host->size >= sizeof(vise_host_api_v1_0)`.
- **1.1 plugin on a 1.0 host:** rejected by `vise_host_compatible()`.
- **1.0 plugin opting into 1.1 at runtime:** a plugin compiled against 1.0 headers never reads past the 1.0 struct size. A plugin compiled against 1.1 headers checks `vise_host_compatible(host)` and then gates native calls on `query_capability("natives")`.

---

## 2. Capability Discovery

Before invoking any native or interface method, a plugin queries the host:

```c
int32_t has_natives = 0;
if (host->query_capability(host->ctx, (vise_str_view_t){"natives", 7}, &has_natives) == VISE_OK &&
    has_natives != 0) {
    /* Safe to call invoke_native / invoke_interface on the script thread. */
}
```

- On an offline host with no native bridge, or on a live build whose profile has `validation.integration != "verified"`, `query_capability("natives")` returns `VISE_OK` with `*out_present = 0`.
- Calling `invoke_native` or `invoke_interface` when `"natives"` is not present returns `VISE_ERR_UNAVAILABLE`.
- Plugins must never infer availability from `abi_minor >= 1` alone; ABI version describes vtable layout, while `query_capability("natives")` describes runtime readiness for the loaded build profile.

---

## 3. C ABI 1.1 Types & Appended Host Functions

### Call Context (`vise_native_ctx_v1`)

All arguments and return values cross the ABI boundary in a fixed-capacity, allocation-free, size-tagged struct:

```c
#define VISE_NATIVE_MAX_ARGS    16u
#define VISE_NATIVE_MAX_RETURNS 4u

typedef struct vise_native_ctx_v1 {
    uint32_t size;                             /* Must be sizeof(vise_native_ctx_v1) */
    uint32_t arg_count;                        /* 0..VISE_NATIVE_MAX_ARGS */
    uint32_t return_count;                     /* Written by host/handler: 0..VISE_NATIVE_MAX_RETURNS */
    uint32_t flags;                            /* Reserved for future extensions; must be 0 in 1.1 */
    uint64_t args[VISE_NATIVE_MAX_ARGS];       /* Caller-populated argument slots */
    uint64_t returns[VISE_NATIVE_MAX_RETURNS]; /* Host-populated return slots */
} vise_native_ctx_v1;
```

#### Slot Encoding Rules

Each slot is a raw 64-bit storage unit matching RAGE's 8-byte script stack cells. Under the GTA VI native calling convention, 16-byte entity handles (`NativeHandle` / `h`) and 3D vectors (`Vec3` / `v3`) span **2 consecutive 64-bit slots**:

| Logical Type | Sig Code | Encoding into `uint64_t` slot(s) | Decoding from `uint64_t` slot(s) |
| :--- | :--- | :--- | :--- |
| `uint64_t` | `u64` | Direct 64-bit value (1 slot) | Direct 64-bit value |
| `int64_t` | `i64` | Bit-preserving cast to `uint64_t` (1 slot) | Bit-preserving cast to `int64_t` |
| `uint32_t` / `bool` | `u32` / `b` (`bool`) | Zero-extended in low 32 bits (`0` or `1` for `bool`, 1 slot) | Low 32 bits (`!= 0` for `bool`) |
| `int32_t` | `i32` | Two's-complement bit pattern in low 32 bits (1 slot) | `(int32_t)(uint32_t)slot` |
| `float` (IEEE-754 binary32) | `f32` | Exact bit-cast (`memcpy` / `std::bit_cast<uint32_t>`) into low 32 bits (1 slot) | Exact bit-cast from `(uint32_t)slot` |
| 16-byte `NativeHandle` | `h` (`handle`) | **2 consecutive slots**: `slot[i] = handle.lo`, `slot[i+1] = handle.hi` (`lo == 0 && hi == 0` is invalid/null handle) | `NativeHandle{slot[i], slot[i+1]}` (16 raw bytes) |
| 2-slot `Vec3` | `v3` (`vec3`) | **2 consecutive slots**: `slot[i] = bits(x) \| (bits(y) << 32)`, `slot[i+1] = bits(z)` (upper 32 bits zero) | `x = bit_cast<float>((uint32_t)slot[i])`, `y = bit_cast<float>((uint32_t)(slot[i] >> 32))`, `z = bit_cast<float>((uint32_t)slot[i+1])` |
| Borrowed pointer | *(C/C++ only)* | `uintptr_t` cast to `uint64_t` (subject to Section 5 lifetime rules) | `(void *)(uintptr_t)slot` |

Never convert `float` to `int64_t` or `double` before storing in a slot; always preserve exact IEEE-754 binary32 bits (including `-0.0f`). In C++20, `vise::NativeCall` (`sdk/include/vise.hpp`) implements `push_u64`/`push_i64`/`push_u32`/`push_i32`/`push_bool`/`push_f32`/`push_handle`/`push_vec3` and the matching `return_*` decoders over `vise_native_ctx_v1`.

### Appended Host Vtable Members

Appended to `vise_host_api_v1` directly after `unregister_ui`:

```c
    /* Invoke a 64-bit hash-addressed native on the active script thread. */
    vise_status_t (VISE_CALL *invoke_native)(
        void *ctx,
        uint64_t native_hash,
        vise_native_ctx_v1 *call_ctx);

    /* Invoke a typed interface virtual-slot method (type_id != 0, 0-based method_slot). */
    vise_status_t (VISE_CALL *invoke_interface)(
        void *ctx,
        uint32_t type_id,
        uint32_t method_slot,
        vise_native_ctx_v1 *call_ctx);

    /* Look up a canonical native name from the loaded build native map. */
    vise_status_t (VISE_CALL *resolve_native_name)(
        void *ctx,
        vise_str_view_t name,
        uint64_t *out_hash);
```

### Status Codes

| Status | Meaning |
| :--- | :--- |
| `VISE_OK` | Dispatch succeeded and the underlying handler returned `VISE_OK`. |
| `VISE_ERR_INVALID_ARG` | Null `call_ctx` / `out_hash`, `call_ctx->size < sizeof(vise_native_ctx_v1)`, `arg_count > VISE_NATIVE_MAX_ARGS`, `flags != 0`, `native_hash == 0`, or `type_id == 0`. |
| `VISE_ERR_UNAVAILABLE` | `"natives"` capability is inactive, host is shutting down, or called outside the script thread. |
| `VISE_ERR_NOT_FOUND` | `native_hash`, `(type_id, method_slot)`, or `name` is not registered for the active profile. |
| `VISE_ERR_INTERNAL` | Host bridge caught an unexpected internal failure. |

---

## 4. Dual Dispatch Model: Hash Natives & Typed Interface Slots

VISE supports two complementary RAGE invocation mechanisms behind a single host registry (`vise::core::NativeRegistry`):

1. **Hash-Addressed Natives (`invoke_native`)**
   - Addressed by a non-zero 64-bit native hash (or a 32-bit hash zero-extended to 64 bits).
   - Standard case-insensitive ASCII Jenkins One-At-A-Time (`vise::core::joaat`) is provided in `core` for engine identifier, model, and namespace hashing (for example: `joaat("chassis") == 0xD418625E`, `joaat("player") == 0x6F0783F5`).
2. **Typed Interface Virtual-Slot Calls (`invoke_interface`)**
   - Newer RAGE / GTA VI script research distinguishes typed interface method dispatch alongside flat hash tables, keyed by `(type_id, method_slot)` where `type_id` is a non-zero 32-bit interface type identifier and `method_slot` is the 0-based virtual method slot.
   - An interface method registered in `NativeRegistry` may optionally carry an `alias_hash` and human-readable `name`, allowing callers to dispatch either by `(type_id, method_slot)` or by its alias hash while maintaining a single descriptor entry.

`core.dll` owns the translation from `vise_native_ctx_v1` to the build-specific engine call frame (argument marshaling, vector fixups, and native table lookup). Plugins never observe raw engine handler addresses or `scrNativeCallContext` layouts.

---

## 5. Safety, Lifetime, and Threading Rules

1. **Script-Thread Affinity:**
   - `invoke_native` and `invoke_interface` are valid **only** on the game script thread (inside a `register_tick` callback or a fiber resumed by the host tick scheduler).
   - Calling either function from `vise_plugin_init`, `vise_plugin_shutdown`, a `register_ui` overlay callback (render thread), or any plugin-spawned worker thread **must** fail cleanly with `VISE_ERR_UNAVAILABLE`.
   - `resolve_native_name` is a read-only metadata lookup and may be called during `vise_plugin_init` to cache hashes up front.
2. **No Raw Engine Pointers Across the ABI:**
   - The host never returns pointers into `game_scarlett_master.exe` or internal script VM structures. Engine objects cross the ABI strictly as opaque integer handles or host-validated IDs.
3. **Borrowed Buffer Lifetimes:**
   - Any pointer passed in an argument slot (such as a UTF-8 string or caller-owned output scalar) must point to valid memory owned by the caller for the entire synchronous call. The host must not retain the pointer after `invoke_*` returns.
4. **Exception & Unwind Boundary:**
   - Native handlers are `noexcept`. No C++ exceptions may escape across the C ABI boundary.
5. **Shutdown Ordering:**
   - Once host shutdown begins, `"natives"` transitions to unavailable and all subsequent `invoke_*` calls immediately return `VISE_ERR_UNAVAILABLE` before plugin `vise_plugin_shutdown` callbacks execute.

---

## 6. Luau Plugin Bindings (`plugins/luau`)

The first-party Luau plugin (`plugins/luau`) remains a pure consumer of the public C ABI (`vise_host_api_v1`) with no private host entry points. `plugins/luau` exposes:

- `vise.joaat(text: string): number` — pure case-insensitive ASCII Jenkins One-At-A-Time hash (unsigned 32-bit) matching `vise::core::joaat`.
- `vise.native.available(): boolean` — backed by `query_capability("natives")`.
- `vise.native.resolve(name: string): string?` — backed by `resolve_native_name`; returns an uppercase `"0x%016llX"` hex string (lossless for 64-bit hashes) or `nil` on `VISE_ERR_NOT_FOUND` / unavailable.
- `vise.native.handle_valid(handle: string): boolean` — returns `true` iff `handle` is a 16-byte string with at least one non-zero byte.
- `vise.native.call(target: string, sig: string, ...): ...` — `target` is a `"0x..."` 64-bit hex hash or canonical native name resolved via `resolve_native_name`. `sig` has format `"<arg_types>-><ret_types>"` (e.g. `"->h"`, `"h,b->v3"`, `"h,v3,b,b,b,f32->"`, `"i32,i32,i32,b->"`). Supported types: `i32`, `u32`, `b`/`bool`, `f32`, `i64`, `u64` (lossless `"0x%016llX"` hex string on return), `h`/`handle` (2 slots, 16-byte raw Lua string), and `v3`/`vec3` (2 slots, 3 Lua numbers `x, y, z`). Arguments may also be `buf`/`buffer` (1 slot): a non-empty Luau `buffer` whose slot holds the address of its bytes for the duration of the call, for natives that read game strings, structs or out-arrays through a pointer. `buf` is rejected as a return type. Text is `str`/`string` (1 slot) on either side: as an argument a Luau string, whose slot holds the address of a private NUL-terminated copy for the duration of the call; as a return the slot is read as a `const char*` and gives a Luau string (at most 4096 bytes), or `nil` when it is null or points at nothing readable. The read is checked, so a wrong `str` return never faults.
- `vise.native.interface_call(type_id: number, method_slot: number, sig: string, ...): ...` — typed interface dispatch with the same explicit slot marshaling.

### Luau Safety Containment

- Raw pointer argument types are **not** exposed to sandboxed Luau scripts.
- Non-`VISE_OK` status codes raise contained Luau errors naming `vise_status_name(status)` so `pcall` catches them cleanly without crashing the host or disrupting peer scripts.

---

## 7. Profile-Driven Native Map JSON Format (`vise.native_map.v1`)

Native hash tables, names, handler RVAs, and interface slot catalogs vary across game builds and are maintained externally as JSON metadata rather than compiled into `core.dll`. The zero-dependency parser `vise::core::parse_native_map_json()` in `core/src/native_registry.cpp` enforces the `vise.native_map.v1` schema.

### Schema Structure

```json
{
  "schema": "vise.native_map.v1",
  "build": "1.0.2.1",
  "source": "reditec/SparkIV & reditec/openrage (MIT)",
  "notes": "External build-specific native, RVA, and interface slot metadata",
  "natives": [
    {
      "hash": "0x4F8644AF03D0E0D6",
      "name": "PLAYER::PLAYER_ID",
      "rva": "0x01234560"
    },
    {
      "hash": "0x00000000D418625E",
      "name": "Vehicle::GetChassis",
      "interface_type_id": "0x1A2B3C4D",
      "method_slot": 3
    },
    {
      "name": "Entity::GetCoords",
      "interface_type_id": 439041101,
      "method_slot": 0
    }
  ]
}
```

### Field & Validation Rules

**Top-level object:**

| Field | Required | Type & Constraints |
| :--- | :--- | :--- |
| `schema` | Yes | Must equal `"vise.native_map.v1"`. |
| `natives` | Yes | JSON array of native entry objects (may be empty). |
| `build` | No | Non-empty string matching a profile build version. |
| `source` | No | String recording catalog provenance / attribution. |
| `notes` | No | String with free-form engineering notes. |

Unknown top-level fields, duplicate JSON object keys, trailing data, documents exceeding 16 MiB, or JSON nesting deeper than 32 levels are rejected.

**`natives[]` entry object:**

| Field | Required | Type & Constraints |
| :--- | :--- | :--- |
| `hash` | Conditional | Non-zero `uint64_t`, encoded as a `"0x..."` hex string (1–16 hex digits) or unsigned decimal integer. |
| `name` | No | Non-empty UTF-8 identifier string. |
| `rva` | No | Optional non-zero `uint32_t` handler RVA relative to the game module base, encoded as a `"0x..."` hex string (1–8 hex digits) or unsigned decimal integer. `0` and out-of-range values are rejected (`NativeMapError::invalid_field`). |
| `interface_type_id` | Conditional | Non-zero `uint32_t`, encoded as a `"0x..."` hex string (1–8 hex digits) or unsigned decimal integer. |
| `method_slot` | Conditional | `uint32_t` (`0` is valid), encoded as a `"0x..."` hex string or unsigned decimal integer. |

Additional entry invariants:

- `interface_type_id` and `method_slot` must either **both** be present or **both** be omitted.
- Every entry must provide at least one dispatch key: `hash`, `(interface_type_id, method_slot)`, or both.
- Duplicate non-zero `hash` values across entries are rejected (`NativeMapError::duplicate_entry`).
- Duplicate `(interface_type_id, method_slot)` pairs across entries are rejected (`NativeMapError::duplicate_entry`).
- Unknown entry fields are rejected (`NativeMapError::unknown_field`).

A build profile (`profiles/<build>.json`) can pair with a corresponding native map file (`profiles/natives.<build>.json`) so `core.dll` loads external mappings at runtime without recompiling binaries.

---

## 8. Research Attribution & Clean-Room Boundary

The external native-map metadata design, GTA VI 16-byte handle / 2-slot `Vec3` calling convention, handler RVA schema, and dual hash/interface dispatch model are informed by open-source community RAGE and GTA VI research by **reditec** in **`reditec/SparkIV`** and **`reditec/openrage`** (MIT licensed), which document RAGE archive containers, script structures, native hash catalogs, and handler RVAs.

Clean-room boundary for this repository:

- VISE contains **no** proprietary game binaries, **no** extracted script dumps, and **no** non-MIT code copied from external projects.
- All build-specific native hashes, names, handler RVAs, and interface slot mappings are loaded strictly as external JSON metadata at runtime under the `vise.native_map.v1` schema.
