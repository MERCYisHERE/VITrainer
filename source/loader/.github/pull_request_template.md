## Summary

<!-- Briefly describe what changed and why. -->

## Verification

- [ ] Built and passed `ctest` in Windows x64 `Debug` and `Release` with `-DCMAKE_COMPILE_WARNING_AS_ERROR=ON`
- [ ] Confirmed public C ABI compatibility (`sdk/include/vise.h` unchanged or documented in `docs/abi.md`)
- [ ] Verified Release package inventory and `KERNEL32.dll`-only static runtime imports (if packaging or CLI hosts changed)
- [ ] No game binaries, assets, dumps, keys, or static game-binary patches included
