# Offline SDK release checklist

Use this checklist for a Windows x64 package candidate built from a specific
commit. The package serves trusted modules in VISE's cooperating offline host.

- [ ] Record the candidate commit and package version. Review the
  [C ABI contract](abi.md) independently of the CMake package version. Keep
  the C exports and structure layout compatible with the advertised ABI
  major and minor. Verify rejected init and orderly shutdown release callbacks.
- [ ] Verify native Debug and Release in the
  [Windows offline workflow](../.github/workflows/offline-smoke.yml).
  Review registration, dispatch, stale handles, ABI layout, Luau limits,
  `WAIT`, and last-good reload coverage on the candidate commit.
- [ ] Build the Release ZIP and run the scripts in the
  [packaged technical guide](../plugins/luau/README.md). Check the file
  inventory, PE architecture, and that the packaged binaries match the
  build outputs. Verify runtime imports on the demo, SDK host, and Luau module.
- [ ] Run the extracted demo from a fresh path with spaces. Observe the
  original script, the successful edit, the rejected edit with the prior
  script still ticking, and orderly exit. Exercise the separate reminder
  starter with real file edits, an invalid save, and a restore that preserves
  its counter and timer.
- [ ] Build the C and C++ samples in an independent tree against the
  extracted SDK. Verify installed CMake targets, incompatible package version
  rejection, exact undecorated exports, and init, two ticks, and shutdown
  in the packaged offline host.
- [ ] Record the final ZIP's name and SHA-256, the hosted run, and the local
  verification in the living progress log. Keep the release notes scoped
  to the cooperating offline host and the verified Windows x64 package.
