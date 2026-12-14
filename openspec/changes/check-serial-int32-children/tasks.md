## 1. Isolated source

- [x] 1.1 Freeze one shared serial source and its dense and sparse transformations.
- [x] 1.2 Describe the private four-lane interface, control and rollback boundary.
- [x] 1.3 Implement the checked root intervals, both lexical cut proofs and ordered closure obligations.
- [x] 1.4 Add checked positive, rejection, stale-layout and two legal source archive cases.

## 2. Private integration and remaining control

- [ ] 2.1 Verify the checked serial group with the existing single-site controls and default-off rejection.
- [x] 2.2 Verify VM one-shot delivery, cancellation on both sides of commit, late callbacks, dense/sparse transfer and aggregate drain.
- [x] 2.3 Verify the Win64 v1 caller/runtime pair, rejection of stale symbols before execution and release exactly once.
- [x] 2.4 Record bounded source, cold package and real Windows execution evidence without claiming general async or production readiness.

Focused checker command for the integration owner in the isolated build:

```pwsh
$env:WANG_P01_TYPED_ASYNC = '1'
cargo test --offline --locked -j2 -p wang-core --test checked_async_child serial::
```

Omit the filter to include the one-site controls in the same binary.
See [Windows evidence](verification.md). The same-source disabled compiler was not built; 2.1 remains open.
