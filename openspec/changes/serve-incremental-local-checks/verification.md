# Verification plan — no result recorded yet

Target Windows x64 MSVC; use private input, temp, output and package-home
directories. Clear Wang environment overrides except the explicitly measured
statistics option. Deny all Git transports and do not use project hooks, remote
repositories or the user's persistent cache. Pre-enrol each tool in an owned,
bounded Windows Job. Record exit, both streams and membership through zero.

~~~powershell
cargo test --locked --offline -j 2 -p wang-cli --bin wang -- inspect::check_session::tests:: --nocapture --test-threads=1
cargo test --locked --offline -j 2 -p wang-aot --lib -- native_cache::tests::persisted_coff_hit_reuses_exact_object_and_never_calls_codegen native_cache::tests::current_source_interface_profile_lock_pruning_and_toolchain_invalidate --exact --nocapture --test-threads=1
cargo build --locked --offline -j 2 -p wang-cli --bin wang
openspec validate serve-incremental-local-checks --strict
openspec validate foundation --type spec --strict
~~~

- Exercise the bounded protocol, real local path dependencies, ownership,
  root and entry containment, permission and exact lock changes, incompatible
  parameter lists and layout changes. For supported inputs, compare the
  current response with the single-request projection. Reject nonlocal
  edges only in the session; do not hand them to an ordinary cold resolver.
- The two independent native-cache checks use private stores and fresh
  compiler-generated objects, not an existing user cache. Require identical
  cold/warm object and metadata, misses for corrupt or foreign entries,
  regeneration after rejection, and misses on the specified key changes.
  The synthetic protector is not proof of OS account protection.
- Freeze copies of `tools/test-plan/wang.toml`, `src/main.wang` and
  `src/inventory.wang`. Run one real `check --json --session` process
  on that copy, with `WANG_WATCH_STATS=1`. Check the original, then
  perform three warm-up and 25 measured changes to a reachable dependency
  result literal. Record each input hash. Never time an unchanged hit as a
  semantic edit. Time from the completed edit immediately before writing
  the check frame through reading a full response line. Require a parse
  miss, reuse of unchanged syntax, one fresh check and zero semantic hits
  per edit. Compare each raw response with a fresh cold `check --json`
  call before the next edit. Rank all 25 durations without clipping or
  discarding outliers; p95 is the 24th fastest. Report this fixed project
  separately from process startup, file polling, installation and execution.
- Include failure and recovery on the same process, clean shutdown and
  the measured CLI, sources and raw receipt hashes. No million-line,
  background daemon, cancellation or cross-platform claim follows.

## Fixed project pin

Use only these unmodified repository inputs for the initial copy (SHA-256):

~~~text
tools/test-plan/wang.toml           A0D43638BA87277D340EEE4F81CF0D05BB8742A781EDEC3F368D678EE8091E80
tools/test-plan/src/main.wang       9FD7F731C8EC7536DDBFD19B67463AAAC0E6F7F6AA4E55157516719DA51973CB
tools/test-plan/src/inventory.wang  B1FD82AB58A0BFE1BBD1841413BBC68D3EAEF86353841561568B36C5F6FBDDA3
~~~

For edit numbers 01–28 regenerate just the copied inventory source from the
original each time. Change the last comparison of `known_host` from
`name == "macos"` to `name == "build-NN"`. On even edits instead call
`session_host(name)` there and append one module-private helper
`fn session_host(name: string) -> bool { return name == "build-NN"; }`.
Each edit changes behavior rather than whitespace. Alternating direct and
factored checks makes the returned function count change on successive edits
so comparing cold bytes cannot pass by repeating the first success. Number
01–03 are warm-ups; 04–28 are the only timing samples. Use exactly this test
copy, never edit or execute the actual inventory tool.
