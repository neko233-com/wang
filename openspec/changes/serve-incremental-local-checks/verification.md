# Windows verification: bounded incremental checks

On physical Windows 11 x64 build 26200 (AMD Ryzen 7 5800, 8 cores / 16
logical processors, 63.9 GiB visible RAM), source
`4dc96a5f946c568cbc3e8a2ef74c1c3ef006b922` (tree
`5790b4a3497056d5cc4154c48f0bd973187ae61b`), directly after the
fixture's original `e9c4c97af13c3995f3a2ab160097bb43e00ce6c5`.
Only the two fixture field spellings changed between the two. No production
code changed after the first test. Isolated target, locked offline Cargo
with two jobs, default Wang options, dev/test debug information disabled.
No runtime object regenerated. The existing x64 Types input marker was
`e7622bd4659682df74d090511cc697e331730e10d0f3eb80ec609e2f0fdddc9f`.

## Focused acceptance

~~~powershell
cargo test --locked --offline -j 2 --message-format=json-render-diagnostics -p wang-cli --bin wang -- inspect::check_session::tests:: --nocapture --test-threads=1
cargo test --locked --offline -j 2 --message-format=json-render-diagnostics -p wang-cli --bin wang -- inspect::check_session::tests::current_bytes_layout_interface_profile_and_locks_control_reuse --exact --nocapture --test-threads=1
cargo test --locked --offline -j 2 --message-format=json-render-diagnostics -p wang-aot --lib -- native_cache::tests::persisted_coff_hit_reuses_exact_object_and_never_calls_codegen native_cache::tests::current_source_interface_profile_lock_pruning_and_toolchain_invalidate --exact --nocapture --test-threads=1
openspec validate serve-incremental-local-checks --strict
openspec validate foundation --type spec --strict
cargo build --locked --offline -j 2 --message-format=json-render-diagnostics -p wang-cli --bin wang
~~~

First group: **4/5** on `e9c4c97a`, exit 101. The frame/flush, terminal
protocol errors, local-admission/root-rebinding and ownership-recovery tests
passed. The layout case got the same correct `E_VALUE_LAYOUT` in both
modes because the fixture assumed a supported signed 64-bit value field.
Only that case was rerun (**1/1**) with legal equal-length `uint32` and
`uint64` fields. Its real size assertion remains 4 → 8 bytes. The initial
field is in the fixture initializer shared with the already-passed admission
case. No claim of rerunning all five on the corrected source. Both exact
native-cache tests passed (**2/2**); both scoped validations passed; the
ordinary CLI was built once. These six tool invocations, including the
initial failure, used independent pre-execution Windows Jobs. All roots
exited within their budgets and drained both streams with zero remaining
members and no forced cleanup.

## PLAN §2 incremental evidence

These are distinct mechanisms: the live check session is a process-local
syntax/checked-program cache, not a loader of persistent native objects.
It always rediscovers and reauthorizes before reuse. The existing Windows
object key is separately tested on the same source. Abbreviations:

- **S**: `inspect::check_session::tests::current_bytes_layout_interface_profile_and_locks_control_reuse`.
- **K**: `native_cache::tests::current_source_interface_profile_lock_pruning_and_toolchain_invalidate`.
- **O**: `native_cache::tests::persisted_coff_hit_reuses_exact_object_and_never_calls_codegen`.
- **Source**: `crates/wang-core/src/driver/native_source.rs`,
  `build_native_source` and `checked_identity`.
- **Watch**: `crates/wang-core/src/driver/source_watch.rs`,
  `SourceWatchSession::build_project` and `same_module`.
- **Object**: `crates/wang-aot/src/native_cache.rs`, `key`,
  `FilesystemStore::load`, `decode` and `get_or_codegen`.

| Obligation | Production binding and observed check |
| --- | --- |
| Content | Source hashes checked module text, roots, paths and edges. Watch compares exact inputs. K changed the dependency body with restored mtime; code and key changed. |
| Dependency interface | Source includes resolved types and function parameters/results. K changed a return type and then rejected a new mandatory argument; S proved actual layout invalidation and refused a stale call. |
| Target | Object binds ISA triple, calling convention and pointer width. K distinguished a second triple as a key only; no other platform ran. |
| Tool version | Object binds the compiler image digest; `crates/wang-aot/src/native_cache/windows.rs::current_image` hashes the current executable. K varied a controlled image identity in the test store, not two installed compilers. |
| Options | Object frames the selection domain, backend/ISA flags and pruning inputs. K observed distinct fast-mode and stem-pruning keys. |
| Authorization | Source binds the selected profile, effective module set and consumed manifests. Watch checks the current policy before reuse. K distinguished two profiles and refused a closed profile despite an existing object; S caught a changed deny and removal of the selected profile. |
| Locks | Source and Watch bind consumed lock digests, including observed absence. K invalidated a changed root lock comment. S caught dependency lock creation, byte change and an unsupported lock version before a checker hit. |
| Invalid entries | O treated wrong-key, foreign-identity, damaged and authenticated non-COFF data as misses, ignored an incomplete stage, regenerated after corruption and read back the valid replacement. This private store used a test protector, not a DPAPI account-isolation test. |
| Cold/warm equivalence | O verified the real generated Windows COFF bytes and serialized evidence on a hit that could not call codegen. Independently, the CLI comparison below matched every complete JSON line including its newline. |

## Measured CLI result

One new session, no benchmark retry. The supervisor used an isolated
project copy, private empty HOME/PATH and temporary directory, with Git
transports disabled. It checked code only. No Wang project, test-plan
command, plugin or acquisition hook was executed. The local-only rule
rejects reached Git, mixed and missing-path dependencies at resolution;
trusted local filesystems are required. This is not an OS sandbox for
remote shares, symlinks or mounted drives.

1. Run `wang check --session --json .` with `WANG_WATCH_STATS=1`.
   Send one `{"format":"wang-check-session/1","op":"check"}` plus LF
   per input, waiting for one LF-terminated reply. Use the fixed initial
   project below, then 28 distinct real dependency edits. The five-module
   function count alternated between 102 and 103. For all 28 edits each
   request recorded four syntax hits, one miss, zero semantic hits and one
   new semantic check. Append to the original inventory a private
   `fn session_bad() -> int { return no_session_implementation(); }` for
   input 29; require a failed check with a source span. Input 30 restores
   the original and succeeds. Send the same envelope with `op` set to
   `quit`. The process exited 1 as required after the earlier project error.
2. After the entire warm Job reached zero, replay all 31 frozen inputs in
   order through separate `wang check --json .` processes without stats.
   Recheck the source hashes before each call. **31/31** cold responses
   matched their warm frames byte for byte. The cold rejection exited 1;
   the other 30 exited 0. All 32 Jobs were enrolled before execution,
   drained both streams and reached zero without forced termination.
3. For each sample start after writing and hashing the input, immediately
   before writing the frame. Stop on reading the full LF-terminated reply.
   Exclude startup, file preparation, cold replay and the three declared
   warm-ups. Include every measured sample, with no clipping. Stopwatch
   frequency: 10,000,000 ticks/s. Ordered milliseconds (inputs 04–28):

~~~text
13.4056 12.8070 12.6797 12.7920 12.6633
12.5193 14.1773 13.2454 13.7796 13.0225
15.2873 14.3083 19.2612 14.9190 15.3540
13.5969 16.9504 14.8383 13.7941 15.5211
14.9143 14.7030 15.5895 14.8306 14.5810
~~~

Nearest rank 24 of 25: **p95 16.9504 ms ≤ 1 s**; p50 14.3083 ms;
maximum 19.2612 ms. This is a fixed-project check-response result, not
a native link benchmark, a large-project guarantee, a daemon, a cancellation
contract or a cross-platform result.

## Artifact references

SHA-256 of immutable private receipts, not reproducibility claims across
checkout paths or toolchain installations:

~~~text
first CLI unit test   1FCBCA2AB5C7FB3A713B98DCB97B7AE752432A601DA6362F73238A3C85FC2DA3
first Job record      CCD07E1A70CB9833E562069A07173D0911580CBCF8E15966881A60E8242A49AD
corrected unit test   8B3CDB96F45BF64B888280FBA53424578A70F29304C58986457CB7CE1245EC7D
cache unit test       BD07EE9145443F30C72777B35E1C31E9AEBA55CAB0E494747A23744CCC1C9CFA
ordinary CLI          641E9D71E907B071272735F344713ACDA3CBDA9BB59388C0669B77AF619EC732
CLI dep file          540F5B9B80380E37F91DB365DF5CA7DD1860C53B06CF9427780DA6947B66105A
two-phase supervisor  C24AC198DDF58DFB3C776010DFF973B3400479F340FB4AE1BECE1D48345B84BB
input plan            F3A375C5A4F62E417A00859B3190046CDA50672420A3DE2B35C25958DDBF63ED
warm stdout           5F7ECE7C05B0C3C906D05E9254FEF3878E7845BF53664E647B14F0E2DF6572C4
warm stats            7575583E07F94AB783293D5CF970B2339AD95EC9433D40F28666B7CB5C3D977D
measurement summary   33D79F0A1B1166F26A27C1358DED9543F7811147FFD8B2233A9F91396CAD153A
~~~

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
