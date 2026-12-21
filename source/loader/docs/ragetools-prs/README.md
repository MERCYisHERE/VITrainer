# Upstream `ragetools/vi-natives` Phased PR Packages

Ready-to-submit, severity-ordered pull request packages partitioning all **1,051** binary-verified GTA VI `xboxsx-930 (1.0.2.1)` ABI discrepancies from [`docs/ragetools-pr-patches.json`](../ragetools-pr-patches.json) (`vise.vi-natives-abi-audit.v1`).

- **Source Binary:** `game_scarlett_master.exe` (ImageBase `0x140000000`)
- **Audit Coverage:** 6,829 / 6,829 handlers across 58 namespaces (`100.0%`, `0` hash/RVA mismatches)
- **Partition Invariant:** `45 + 192 + 814 = 1,051` patches (`0` overlap, `0` dropped)

## Phased Submission Plan

| Phase | PR Package (Markdown) | Machine-Readable JSON | Severities | Patches | Focus |
| :---: | :--- | :--- | :--- | ---: | :--- |
| **1** | [`phase1-critical-45.md`](phase1-critical-45.md) | [`phase1-critical-45.json`](phase1-critical-45.json) | `critical_crash_hazard` | **45** | Fixes 45 binary-verified crash hazards in GTA VI `xboxsx-930 (1.0.2.1)`: 28 multi-cell struct returns (`16B`–`80B`) misdeclared as 1-cell `-> Any` (causing return-buffer stack corruption) and 17 out-pointer vs. by-value / split-merged 16-byte handle ABI mismatches. |
| **2** | [`phase2-high-192.md`](phase2-high-192.md) | [`phase2-high-192.json`](phase2-high-192.json) | `high_abi_mismatch` | **192** | Fixes 192 high-severity ABI and attribution discrepancies in GTA VI `xboxsx-930 (1.0.2.1)`: 64-bit `u64` MurmurHash3/handle width mismatches, AVX2 `ymm` multi-slot by-value struct parameters, packed 8-byte `Vector2` / `{u8, u8}` ABIs, unzeroed partial return slots, and 4 misnamed/misattributed handlers. |
| **3** | [`phase3-medium-cleanup.md`](phase3-medium-cleanup.md) | [`phase3-medium-cleanup.json`](phase3-medium-cleanup.json) | `medium_behavior_stub`, `info_any_upgrade` | **814** | Completes the remaining 814 binary-verified discrepancies in GTA VI `xboxsx-930 (1.0.2.1)`: 361 medium behavioral/structural cleanups (NOOP/const stubs, skipped/unused parameter slots, hard scalar/vector mismatches, `u32` zero-extended returns, 16B scenario-point low-qword reads, and 9+2=11/11 `signature-differs` promotions), 10 shared-implementation alias groups (23 natives), and 453 pure `Any` -> concrete x64 type upgrades. |
| **Total** | — | [`../ragetools-pr-patches.json`](../ragetools-pr-patches.json) | All 4 severities | **1051** | 100% of audited ABI discrepancies + 2 baseline `signature-differs` confirmations + 10 impl alias groups (23 natives) |

## Recommended Upstream Submission Order

1. **Submit Phase 1 first (`phase1-critical-45`):** Eliminates all 45 hard crash hazards (28 multi-cell `16B`–`80B` struct returns declared as 1-cell `Any` + 17 out-pointer / split-handle ABI mismatches). Smallest diff, highest safety impact.
2. **Submit Phase 2 second (`phase2-high-192`):** Fixes 192 silent-failure & wrong-data ABI mismatches (`u64` hash/handle widths, AVX2 `ymm` by-val structs, packed 8B `Vector2`/`{u8,u8}` params, unzeroed partial returns, and 4 misnamed handlers).
3. **Submit Phase 3 last (`phase3-medium-cleanup`):** Documents 109 NOOP/const stubs, completes all 11/11 `signature-differs` promotions, maps 10 shared-implementation alias groups (23 natives), cleans up skipped/unused parameter slots, and upgrades 453 `Any` types to concrete x64 types. If upstream maintainers prefer smaller PRs, Phase 3 can be split into `medium_behavior_stub` (361) and `info_any_upgrade` (453) directly from `phase3-medium-cleanup.json`.

## Regenerating & Verifying Packages

All files in this directory are generated deterministically by [`scripts/generate-ragetools-prs.py`](../../scripts/generate-ragetools-prs.py). Do not hand-edit generated files; regenerate or verify drift with:

```bash
# Regenerate all phased PR packages
python scripts/generate-ragetools-prs.py

# Drift check (CI / pre-commit)
python scripts/generate-ragetools-prs.py --check

# Unit tests (partition completeness, zero overlap, check mode)
python scripts/test-generate-ragetools-prs.py

# Full repo integrity check
python scripts/check-repo-integrity.py
```
