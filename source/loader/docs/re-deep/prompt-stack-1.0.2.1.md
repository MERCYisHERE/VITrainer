# Active prompt stack on 1.0.2.1

Read-only inspection of the loaded image and prompt manager, 2026-12-22.
Addresses below are image RVAs. Offsets are in bytes.

The camera update at `0x422414E` loads the CAMERA hash (`BD4A4D8D`).
At `0x4224167` it reads the manager pointer from `0xA9B3E18`, then passes
the count at manager +`0xBF4` and array pointer at +`0xBF8` to `0xBC3240`.
The same lookup follows for CINEMATIC (`B36375C2`) and FIRST PERSON
(`5596A781`). The array contains pointers to prompts. Each hash is a
32-bit value at prompt +`0x24`.

* `0x52E0CB9` checks the count against the capacity at +`0xBF0`, appends
  the pointer and sets bit `0x20` at prompt +`0x88`. The manager has
  inline space for 64 pointers at +`0xC00` (`0x36D4592`).
* `0xBC326B` checks vtable slot +`0x4A8`. On the sampled rows this
  resolved to `0x502F70`, which tests mask `0x10` at prompt +`0xDC`.
  If clear, a matching row passes. Otherwise the linked object at
  +`0x1F0` must exist, its dword at +`0xBD8` must be zero, and either
  the input check at `0x4FBD200` must pass or byte +`0xC7` must have
  bit `0x20` set.
* `0x417E80` goes through `0xD22BB0` to `0x36D11A0`, which searches
  the much larger registration pool at +`0xAC` / +`0xB0`. A sample
  had 33 registered prompts but only four in the active array.
  CAMERA and CINEMATIC were registered even while absent from that array.

The active array can include rows retained across frames without another
registration. No camera-menu interaction was performed to identify the
MARKERS or REMOVE DESTINATION hashes.
