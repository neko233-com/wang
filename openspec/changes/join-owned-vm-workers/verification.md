# Owning VM worker shutdown: Windows x64 focused receipt

Measured source `55c939daa9dd80aad4a598b3c0454552928ab7db`, tree
`f3893f04ad0d721f86f7adfae155fd442e487560`, based on
`620a110821d56048dc0e781e6647cde5c6a6e4f8`.

## Scope and results

```pwsh
cargo test --locked --offline -j2 -p wang-core --lib interp::owned_workers:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate join-owned-vm-workers --strict
openspec validate hot-reload-modules --type spec --strict
```

One clean Windows MSVC test run passed 3/3, 147 filtered, 0.05 s test
time. The build used a private target, no Wang environment overrides,
and no other live Cargo root at admission. The three existing reflection
dead-code warnings did not affect the result. Both targeted strict
validations passed with empty stderr.

- `interp::owned_workers::owned_workers_finish_drains_checked_descendants_and_joins_grown_workers`: an attached VM sharing the queue could not finish it. A real checked Wang parent started in a one-worker pool and acknowledged readiness; only then could it receive release and start and join a linked checked child. The child produced the actual signal 42. Taking the terminal result joined two real OS handles, including the worker grown for this join, with no worker panic. A queue Arc stayed alive through shutdown.
- `interp::owned_workers::owned_workers_finish_waits_for_the_real_deadline_service_before_joining`: accepted ordinary Wang work used an actual short checked deadline task, returned its signal 83 after its successful Join, and all locally created workers were joined without panic. The existing timer idle route remained in use; this did not exercise the test-only local-I/O service.
- `interp::owned_workers::owned_workers_finish_on_vm_without_admissions_does_not_create_a_pool`: terminal consumption of an idle VM without scheduled work returned zero joins and did not create a pool.

This is explicit terminal ownership, not a change to load, hot publication
or implicit Drop. It is not an unload authorization, a DLL/ABI or server
shutdown test, caller TLS proof, preemption of arbitrary host code, or a
new claim about resumable/foreign workers or other platforms. The test
executable is a Rust library harness, not a deployed plugin host.

## Process evidence

Each job enrolled before execution and reached both EOFs, exit 0 and
zero active members naturally; no forced cleanup was needed. The extra
member briefly observed immediately after the canonical validator's
root exit was not identified.

| Job | PID | Exit | Active at root → final | Observed / limit ms |
| --- | ---: | ---: | ---: | ---: |
| Focused Cargo | 29700 | 0 | 0 → 0 | 63340 / 300000 |
| Change strict | 46324 | 0 | 0 → 0 | 1689 / 20000 |
| Canonical spec strict | 118876 | 0 | 1 → 0 | 694 / 20000 |

Retained file SHA-256:

```text
4AB4ED0D2CB08BACFB65C7B38386883A934718752EE8B1781FBF720FB00536F2  inputs.json
CC5D510B3E930BC9D1DEC8515C66EAD35234D4B1738DFD07B68F49A2265ECF89  compiler-artifact.json
898FD8107862F83D9B4818819026A2D8AC02196C1774166D9BB88204197FCC0D  artifact.json
C0D9C160EE84764491AADBC9DBE347960812F1901627E7AEC5241AAB29E6D1FB  wang_core test image
77D1DC30CD63DC52E16EBC09A35DCFA182AA4C0DA84584670D19FF5C2ED200C5  wang_core test depfile
3F53E1AC1CA9FF0C4602D04E4A4913C6CADBE6E4A5725B51C97EA02FE5610504  focused.out
71CB9A878BD43A85152FDC52F318EA97D0069707E7E4B63DF552AAD455EC0C3B  focused.err
E8AD215E2689D87313F625B39A7D383EB4E52DC812C3BB6B99E4E2617CC84DB2  focused.job.json
A99A349A9332F4B1D8BFCFAE35E8F028DF0E579008FE573DCC61D0DC76FCA34A  change.out
81D0FC4F740A641406EBCAAD8C7DA4253F016D8D589D3B6C808D5E0D86CDA947  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
7C4E0026B0D82C447C1EC6FEFF84E1A8ED5B8F0020FD764F5967EAC093BE3FD0  spec.job.json
```
