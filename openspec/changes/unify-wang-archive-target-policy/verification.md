# Verification

NEKO233 Windows x64, MSVC, isolated base cb265ea. Only affected checks:
- cargo test --locked --offline -p wang-core --lib archive_target: four passed, including ABI/role before source and synthetic five-OS policy cases.
- cargo test --locked --offline -p wang-host -p wang-embed --test archive_target_policy: the two Windows C-export regressions passed. The real plugin path ran tagged and untagged server archives only. Embed cold-loaded all four known tags, preserved active v2 state across valid hot replacement, and preserved it across unknown cold/hot targets rejected at decode.
- cargo build --locked --offline -p wang-cli: passed. On a one-module scratch project, build-lib --target IoS produced ABI 2 / ios / wanglib-ios; build --mode lib produced ABI 2 / server / wanglib-server; build-lib rejected app and x86_64-pc-windows-msvc with exit 1 and no archive.
- OpenSpec strict for this change and mobile-hot-update; staged diff check.

No AOT/native triple behavior, public C ABI, artifact wire layout, external repo, product, other OS runtime or full-suite execution changed or claimed.
