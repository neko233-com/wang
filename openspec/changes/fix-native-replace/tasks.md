## 1. Native runtime
- [x] 1.1 Measure and write replacements safely and regenerate the embedded types object.
- [x] 1.2 Verify long input in both test modes and recheck the original Editor fixture.
- [ ] 1.3 Document and run repository gates.

## 2. Local validation, Windows x64 (2026-12-12)

- Compiled runtime-types-x64-windows.obj with the freestanding MSVC flags from the build script. SHA256 7EBF5848D06BC06C88ECE76649433B95BC9B69E88F4FE322CB24FE303FE048CB. Rebuilt release CLI; both replacement cases passed in interpreter and native mode. The original 9554-byte gameplay fixture now passes in BlackEngine-Editor (build/fix-code2.log); 3D also passed (fix-code3.log).
- MSVC toolchain: cargo check --workspace, cargo test passed. tour, gc, interface and logging outputs matched build-cpp (timestamps normalized). Interpreter: 160 passed, one skipped at -j 1 and -j 8 on release; one prior debug concurrent run saw native-log delete capability denied. Native suite: 100 passed, 0 failed, 10 unsupported files.
- Gate 1.3 remains open. External dependencies: test-libraries stops on missing wang-orm; aot-libraries stops on the old lowercase APIs in the independent wang-redis repository. No external library source edits. See build/replace-test-libraries.log and build/replace-aot-libraries.log.
