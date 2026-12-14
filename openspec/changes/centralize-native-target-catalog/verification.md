# Windows verification

NEKO233, Windows x64 MSVC, local offline build. Base: a5b6e216defa6c889ea9e0b441d1087ce71c3b9d.

- `cargo test --locked --offline -p wang-aot --lib targets::tests`: 2 passed.
- `cargo test --locked --offline -p wang-cli --test native_targets`: 1 passed. A real CLI child reports the configuration winner and neither invokes nor prints dummy compilers.
- `wang build-bin examples/hello.wang --target win64 --no-plugins`: real AOT PE and embedded-runtime evidence in the artifact manifest. Executable stdout `hello wang, total = 10`; exit 0.
- Change and build-profiles OpenSpec strict: passed. No cross-platform builds, SDK invocations, or platform readiness claims.
