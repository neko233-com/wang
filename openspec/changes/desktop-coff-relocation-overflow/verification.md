# Windows x64 · targeted validation

- 24 passed, 0 failed: `cargo test --locked --offline -p wang-aot --lib linker::coff`. Synthetic 1,000,000-entry test inspects every REL32 in the final image, without launching it. Local log: `target/editor-coff-tests.log`.
- Re-linked the original BlackEngine-Editor object (release-209bcbc6f18a4593910d9cf103aa5335, .text: 67,845 physical / 67,844 actual) with the prior runtime objects via a temporary isolated test calling link_pe32plus. Image generated, not run. Log: `target/editor-coff-relink.log`. The old object references wang_sys_dispatch, so it cannot be mixed with the newly regenerated runtime ABI.
- Fresh CLI in isolated target directory with matching regenerated runtime objects (SHA256 of CLI 4DD0320D8E0A8C50997A2D39229790E91B7798FCA7F7B44E732546F643ED59C9). Separate Cargo target avoids stale absolute include paths in wang_aot_assets.rs. No replacement of target/release or global CLI.
- BlackEngine-Editor at the time of the investigation native app, plugins off: 87 modules, 1,757 functions. .text: 66,156 physical / 66,155 actual. MSI offline rebuild identical to EXE 00B113810DA478CCD00FDDC73409945F0F0D055F3B82DCC31CFB9AF1AFAE89A8. Both editor test backends passed 554 tests. StudioMain opened maximized and responded after guarded update.
- Targeted verification only, not a workspace or cross-platform release gate.

## Isolated baseline comparison (not the integration candidate)

The same relocation decoder was exercised separately against Wang 43cff61 on Windows x64 (Rust GNU host, locally rebuilt runtime objects). The COFF suite passed 19 tests on that baseline. The initial checkout lacked matching runtime objects; regenerate them before testing native executables. After regeneration two parallel bundle tests collided on temporary paths. A serial Cargo run and a subsequent default run each passed 202 tests. No runtime objects or test harness changes are included here.

The evolving integration branch still requires centralized acceptance. These earlier observations are not a release or cross-platform result.
