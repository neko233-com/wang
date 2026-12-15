# Verification: worker profiler attribution

Measured Windows x64 source: `f301c019c5f50386321ddd8e4801e8bac870e181`, tree `b3a6a35c6b600d0508e02feb3e744967670f2773`.

```text
cargo test --locked --offline -j2 -p wang-core --lib interp::profiling_tests::profile_samples_follow_their_admitting_root_and_exclude_unprofiled_workers -- --exact --test-threads=1
openspec validate --strict attribute-vm-worker-profiles
openspec validate --type spec --strict profiler
```

- Rust: 1 passed, 199 filtered out. Both profiled roots recorded exactly one main and five worker calls (ordinary, nested linked child, detached job and both leaves). Counts by function and worker tag agreed, with no skipped samples at rate 1. Enabling B before A's work and running unprofiled C did not change B's empty report before its own run. All three owned worker pools joined; each captured profiler sink was released after its last owner was dropped.
- Dedicated and canonical OpenSpec: both valid. Each check ran once in a separate BeforeExecution Job, with 180 seconds for Cargo and 15 seconds per spec. All exited 0, reached both stream EOFs and drained naturally to zero active members without forced cleanup. One canonical job briefly still showed an active member at root exit; it had exited at the actual acceptance point.
- First attempt on `dc31549f4cbae9bd5fbbca9958e368b48ebd0107` failed during compilation with E0027: the discarded continuation's exhaustive field pattern had not named its recorder. No test or validation ran on that attempt. The sole correction releases the optional recorder after publishing the existing terminal result and before releasing the scheduler ticket.

| Physical evidence | SHA-256 |
| --- | --- |
| First failed compiler stderr | `4098F63F4C389D2A3FE09FA4903AF083349968362A292307F6D7D8F8DAC2614A` |
| First failed Job | `7D554E217BF05EA97023EBCA3FE9873E325C4A0FBA0AFBD8B52F6B3FEE20792D` |
| Measured source/tool manifest | `8A1DFBF510E8271BF41ADFCF20A69C8A46E18A947EE187DCAD13FB4A67AA5EC5` |
| Cargo test stdout | `647D30A80D020E8853D4924AD9D09077BA16B797D7A5D4A4CA034D9F9AB94655` |
| Cargo test Job | `32438E9A764C6A3E90E04D4A5D0C396EF494812CBD600AC25BE6D5C0DEFC8C92` |
| Cargo-announced test PE | `1D764BC5A0AE8B4A65D811A0350F2846A9AF5C07BEB833A7104210FC1008C8A9` |
| Matching compiler dependency file | `5ABD2023E433C4CC1874DC728D1B67E5CA6765CC6C93BB8DCAC5DA851BEF94F0` |
| Dedicated strict stdout / Job | `841C185CFC01152DAF097AEFFAABA08B02C84EF55CB5DAFCC07B78DAD18ADCDD` / `852847641EBD6F71E79FC205F950C048F1038B10B4336347313A7A239DD4ECC1` |
| Canonical strict stdout / Job | `3BB3BAEE30FF21032FD8E6CFC8A775AA6233E8C104B49F8ECFC81D59DDDBBD13` / `BC873974E449B1396766737A664EDF630A88D8211629CE99F33C6FBC41A2EC0E` |

This is VM-run attribution, not an end-to-end `wang pprof --json` check. The recorder is propagated through continuation jobs, but this fixture does not exercise continuation turns or count direct resumed-body time. Native execution, other platforms, allocation attribution, and the broader observability contract are not verified here.

## W72 integrated verification

The default CLI from `1d6cef46390477976e74488efe716dc2f54c09f4`
(tree `d2ea5b88861d59acda5732f632cf7f0738b58c0c`) ran exactly one
bounded local VM `pprof --json --sample-rate 1` case. Its complete
`wang-pprof/1` report contains the six expected functions once each:
`main`, `ordinary_proof`, `nested_child_proof`, `ordinary_leaf_proof`,
`detached_proof` and `detached_leaf_proof`. Exactly one sample belonged
to main and five to worker tags; zero skipped. The process returned 0,
stderr was empty, and both streams and the Job drained naturally.
Worker identities and timing are not portable assertions. No native
profiling or resumed-frame timing is certified.

Stdout SHA-256 `3EB8FDCC5AA2AC70A50DBFF8421A4EEA82B27D9B2CB123B713BFEA1FCA5613E9`,
Job SHA-256 `04D7CA9C3F2815C4A8EDEDDE6C440664231C1A25264E870D0F2ED606E1B3F653`.
