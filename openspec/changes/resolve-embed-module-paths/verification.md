## Focused Windows evidence

Run `cargo test --locked --offline -p wang-embed --test module_dispatch` in the local Windows x64 MSVC shell. The fixture calls the exported extern C init/load/call/shutdown functions with scalar arguments and a checked archive.

- Baseline `bc1e09e`: the ambiguous basename returned OK rather than status 5; exact root dispatch returned 107 (nested UI) instead of 507 (root).
- With the fix: 2/2 tests passed. Both import orders reject the ambiguous selector before mutation; candidate paths are sorted; root, entry, qualified Windows paths, and unique basenames call the intended methods. A missing qualified path cannot call a module elsewhere.
- No public struct or ABI change, native codegen or other-platform claim. The host-mirror test executes the exported Rust C ABI entry points; it is not independent C DLL linking evidence.
