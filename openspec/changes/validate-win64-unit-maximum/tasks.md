## 1. Native implementation

- [x] 1.1 Coordinate the single capture and shared checker proof, and isolate the width code from existing selectors.
- [x] 1.2 Preserve the bounded spill and control domains; add the gated compiler test for masks and corrupted sites.
- [x] 1.3 Run a bounded MSVC probe covering malformed words, terminal observations, parked cancellation, invalid rearm and release.

## 2. Coordinated checks

- [x] 2.1 Rebuild the runtime COFF with the shared checker and run the gated Rust test.
- [x] 2.2 Compare the migrated Wang fixture in source VM, cold archive and default Win64 PE and check the disabled compiler.
