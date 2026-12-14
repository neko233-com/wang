# Explicit direct Git update: Windows verification

Foshan, Windows x64 MSVC, tested source `859cf409fe00d0c62f9e033dddaac7038d1318bb` on `2fd713088c5cfbe89fdf419a071f73621147b2b6`. The CLI was built once by the integration test in the default production configuration (no experimental Wang switches, dev/test debug info set to 0). The integration executable's fresh dep-info named that exact CLI path. The corresponding CLI and core unit dep-info covered the CLI entry and `manifest/update.rs`. The linked CLI and the executable selected by the test had identical hashes. The Wang CLI integration test and the two specification checks were run without administrator privileges. No second Cargo build.

## Scope and command

With native Git first on PATH, run in a bounded Windows Job assigned before entry. The [fixture](../../../crates/wang-cli/tests/git_update_ref.rs) creates its own disposable origin, separate caches, isolated Git configuration and Wang home. Only `file://` transport is allowed for updates; ordinary get and source execution disable transport. No service or external repository is required.

```pwsh
cargo test --locked --offline -j 2 -p wang-cli --test git_update_ref -- --test-threads=1
openspec validate refresh-exact-git-dependency-ref --strict --no-interactive
openspec validate package-registry-git --type spec --strict --no-interactive
```

## What the single test asserted

- The fixture starts at A (library returns 11). The branch advances to B (22), the default branch to C (33), and an annotated tag with the branch's name stays on A. Warm and cold branch updates starting from the same lock selected B and wrote byte-identical locks. Updating without a reference selected C. Tag plus branch selected the annotated tag's commit A in both caches. Explicitly naming a new lightweight tag selected C.
- All 14 successful resolutions (nine updates and five ordinary offline gets) checked the lock commit and the actual detached HEAD, then ran the importing Wang project and checked exact output. Ordinary get kept the installed pin even after the origin changed.
- Four rejected updates returned exit 1, emitted the expected diagnostic with no success output and preserved the lock bytes: missing branch despite a same-name tag and prior fetch, moved locked tag in both an existing and a fresh cache, and malformed branch name before cache creation.
- The two targeted strict OpenSpec validations passed. This is one sequential, direct dependency: no multi-writer cache, transitive lock, interrupted write, remote authentication, full platform gate or release claim. No simulated Git command failures were used to force an invalid object ID or a post-checkout HEAD mismatch.

## Process and artifact evidence

| Invocation | Result |
|---|---|
| Cargo (210 s ceiling) | Cargo exited 0; 1 passed, 0 failed in 20.69 s. **The outer supervisor failed its natural-drain check**: one member was still active after 3 s. Its identity was not established. Only the private Job was stopped; root exit and zero active members were confirmed. |
| Same test executable, directly (90 s ceiling) | With unchanged CLI and test hashes, `--test-threads=1 --exact explicit_git_update_uses_the_selected_remote_commit_only` exited 0; 1 passed, 0 failed in 18.29 s. The independent outer Job recorded 32 Wang members, then zero active members and an empty process list at natural completion. No cleanup termination was required. This is a targeted isolation check, not a second independent functional test. |

The inner per-command Job limit was 45 s. Both stdout and exit results were saved before evaluating the final drain check. The first supervisor failure remains recorded; the isolated pass does not classify that member or certify Cargo cleanup generally.

| SHA-256 | Value |
|---|---|
| Wang CLI | `DE5978AFDFE0850F2BA326170F4E09D1F095603AAA0FBF5465FF315A67E91F7B` |
| Integration executable | `E7B5795762BCFF93CB19BAA17FC8C62BD4ECA42093C752ACB57E6143547D2607` |
| Cargo stdout | `07CE2F65372D87E3C9F276F0664498516BAD4EC3C2649BB71DAE70755F3A3D31` |
| Isolated stdout | `B4C7EFC75A48259F6D54CA28505A6D9067AFFA5E52F6A418C8E264CB58CA2776` |
