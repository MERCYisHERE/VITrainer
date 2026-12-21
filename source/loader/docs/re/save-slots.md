# Story save slots in Scarlett 1.0.2.1

Static, read-only analysis of `game_scarlett_master.exe`. Preferred image base
`0x140000000`, PE timestamp `0x6AF783D4`, image size `0x0B06D000`, and SHA-256
`e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`.
All addresses below are RVAs.

## What enforces the limit

The title's save manager recognizes **15 manual containers** (`SARC0000` through
`SARC0014`) and **one autosave container** (`SARC0015`).

| RVA | Evidence |
| --- | --- |
| `0x02895850` | Formats the container name with `%s%04d` (`0x06784E32`) and `SARC` (`0x062FA800`) into a `0x16`-byte output buffer. The unsigned index check at `0x028958A2` rejects values of 16 or greater and leaves the output empty. For every accepted index, the helper at `0x028958B0` receives the successful check result and returns a zero adjustment, so the suffix is the original index. |
| `0x028B8330`, `0x028BBB30` | The automatic save path selects index 15 for a negative slot argument. The second routine explicitly formats index 15 and compares it with the active container name at `0x078B4880`. |
| `0x028954E0` | Matches container names against the manager's metadata. The loop at `0x02895695` to `0x028956A7` visits 16 canonical indices. The straight-line code through `0x02895818` computes a count from exactly 16 entries and stores it at `0x09DF77D0`. |
| `0x02894FE0`, `0x02896F20`, `0x0289B490` | Independent index checks reject values above 15 before looking up slot state, metadata, or the per-slot operation record. |
| `0x0289CE60` | The slot-list selection routine clamps caller capacity to 16 at `0x0289CF58`, loops over 16 canonical indices, and uses 16 stack entries of `0x18` bytes (`0x180` bytes at `rsp+0x40`). Its paths include unrolled checks of the canonical entries. |

## In-memory layout and blobs

| Location | Verified size or fields |
| --- | --- |
| Metadata at `0x078B4AD0` | 32 records of `0x138` bytes (`0x2700` total). The backend registers this pointer and count at `0x028D10F0` and `0x028D10F7`. The manager reserves the first 16 entries for canonical slots and uses entries 16–31 when reconciling enumerated metadata. Each record has `0x80` bytes of header-derived data at `+0x08`, an in-memory container name at `+0x108`, and a 32-bit field at `+0x134`. See `0x028D0D70`, `0x028D0DB0`, and `0x02896F39`. |
| Slot operations at `0x078B71D0` | 16 records of `0xC8` bytes (`0xC80` total). Initialization is unrolled in `0x028948F0`. The indexed operation at `0x0289B490` uses bytes `+0xC4` and `+0xC5`. |
| `Save Game Header` (`0x0677E1DA`) | A `0x128`-byte blob. The writer at `0x028D1EA0` sets version 6 at `+0x00`, payload length at `+0x04`, payload checksum at `+0x08`, and header checksum at `+0x0C`. The reader at `0x028D3410` checks the blob length, version, lengths, and checksums. |
| `Save Game Data` (`0x06785E6E`) | Variable-length payload. The writer passes pointer `[state+0x648]` and byte count `[state+0x758]`. The reader checks the payload against the header length, a `0x171`-byte minimum, and the current bound at `[state+0x758]`, then copies into `[state+0x650]`. The runtime blob result records are `0x18` bytes each with a name pointer at `+0x00`, a 32-bit size at `+0x08`, and a data pointer at `+0x10`. |

VISE's [save blob hook](../../core/src/save_blob.cpp) recognizes the `SARC`
prefix and stores extra named blobs alongside the game's data. Its 16-name
and 4 KiB-per-blob limits apply to the VISE API.

## Feasibility

The container names and per-save blob layout can describe an additional save.
Using one safely in the stock UI would require coordinated changes to the
title's index mapping, autosave reservation, fixed operation records,
metadata reconciliation, and slot-list construction. Changing the formatter
bound alone would leave the other fixed bounds and adjacent globals in play.
The shipped UI's own limits and the provider's container quota were outside
the evidence established by this static pass.
