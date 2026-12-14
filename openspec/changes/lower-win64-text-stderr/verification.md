# Windows x64 checked string stderr: W42 + W43 joint gate

Foshan, 2026-12-15 (UTC+08), Windows MSVC x64. **Two exact CLI tests passed in one invocation.** The paired [UUID receipt](../align-win64-uuid/verification.md) describes the separate structural checks. No full suite, hosted build, public CI or other platform.

## Source and runtime identity

- Started at W41 `9cac14cb742e270196a608074d23497544f50575`. Applied W42 `102308f9b9e4a9187c59591915f51924b2f4fbbb` as `9a3a917fea73437c983ff0bf93550d728a7c0e1b`, then W43 `e769267a2e537af590c76605133cda8ff5c2f57f` as `33f11bb558572bf0e47106226303360c6661d548`. Each pick preserved 11 exact file blobs. The only shared file, `docs/stdlib.md`, changed in distinct sections; checked the added and removed lines of both deltas.
- Built from that combined source. Only the tracked FS object changed in `b86638aa72d4794d02559ca5fc521dae3db509e9`, tree `412a75cab2a794bfca153a5500386917399b7eaf`. That is the tested tree, before the documentation receipt.
- Confirmed all 25 runtime source, assembly, input-list and build/supervision script files. Unchanged inputs used the Windows baseline's raw bytes only after Git blob comparison, including LF-only legacy includes and `chkstk.asm`. Raw `runtime.c` SHA-256: `EB7F0AAE5376F5F899D8D826E8166C2481871E3DAB18E6A3324B91924962343D`. Post-build input hashes and the six-input types marker still matched.
- MSVC 19.44.35228.0, ml64 14.44.35228.0, SDK 10.0.26100.0. One complete runtime build merged the x64 stack probe. This was **not** a types-only build. Rebuilt sync and log differed in bytes, so the private checkout used the exact unchanged reference sync/log objects before Cargo. No claim of byte-reproducibility across build directories.

Selected AMD64 COFF objects, verified byte-for-byte in the tested CLI:

| Object | Bytes | SHA-256 |
|---|---:|---|
| runtime-fs-x64-windows.obj | 146313 | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` |
| runtime-types-x64-windows.obj | 341655 | `7BD81639D506A3248858C157DCD123AEC008EAF7AD11B70524D86E9D5093EE7D` |
| runtime-sync-x64-windows.obj | 33165 | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` |
| runtime-log-x64-windows.obj | 52457 | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |

## Focused execution

In an isolated, clean worktree use a fresh target directory, default runtime features, no Wang environment overrides, and pre-enrolled private Windows Jobs around each command. Check the four objects and restore the known unchanged sync/log bytes if necessary **before** invoking Cargo.

```powershell
pwsh -NoProfile -NonInteractive -File scripts/build-aot-runtime.ps1
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline -j 2 -p wang-cli --test scalar_text_reads --test uuid_windows -- --exact win64_eprintln_writes_only_the_checked_line_to_stderr uuid_fields_in_source_cold_archive_and_win64_pe --test-threads=1 --nocapture
```

Runtime Job PID 94564: exit 0, 2.241 s of 120 s. Cargo PID 104320: exit 0, 115.545 s of 780 s. Both roots exited normally; each outer Job still had one unidentified member after the grace period. Stopped only those Jobs and confirmed zero active members. Each of the ten inner images used a 20 s deadline, returned 0 and reported no supervision issue. No fixture scratch directories remained.

The harnesses each reported one passed, zero failed; the unrelated scalar allocation case was filtered out. A first postprocessor expected the UUID test name and `ok` on one line. Its false negative was resolved against the original stdout: exactly six input-marker dependency lines appear between the name and `ok`. Verified both exact names and both result lines without repeating the run. The compiler reported eight wang-aot and three wang-core warnings.

| Artifact | SHA-256 |
|---|---|
| wang.exe (32,234,496 bytes; both test depfiles identify the same CLI) | `9CB382819A250BA3F13A9E8541DF7945C93AD3F37749B86F5B6B7062DB17F8D5` |
| wang.d | `89BF716A533F77DB85502D2964CEC837A43F9ABF70D9E6FCC2C0681AB7AFABD8` |
| scalar_text_reads-f743b3c457e27367.exe | `3A8F0496FD9B865CB29A3F177DA2859D0BB611E2B527B4E4B4487CC62FD8994B` |
| scalar_text_reads-f743b3c457e27367.d | `DC10AA3D0B7B30181913FA3042A13680674B7AD0FBFA3326FCA48A174866EBED` |
| Runtime build stdout (empty stderr) | `38B2E1731B2072C4792E71850FDEB5EBD1967FA2A47CAC0D698995066BB650F0` |
| Cargo stdout | `17155CD923F7C057DEF72F8A6CF270EA3CF829D73B9E5F12CBD32C144DCBA4A8` |
| Cargo stderr, including compiler diagnostics and test receipts | `646D74D085144AAF2BE342FDB5C6FAC4B3BC3C785C20422B419EC2FBBB68D42A` |

## W42 observations

Source `crates/wang-cli/tests/support/win64_text_stderr.wang` SHA-256 `64E57CFFE07C4BA0CF47AABE6CAB2D8FBE1113D94B17E0FE8675D7F1AAAF6085`. The standalone default self-linked x64 PE produced by this CLI had SHA-256 `9274A6315288F49AAA6FF955AB20E91D086A094A2EC20B592B09EBAF72A21EAA`. Source VM, a cold directory with the copied archive and separate home, and this PE each matched these byte strings independently:

- stdout: 29 bytes, `begin\ncalled\n王\0茶🍵\nend\n`, SHA-256 `B445EB7163BD6C1E18FB55C429C0FEEADE1C954272CD5266388B3577D91636DE`.
- Application stderr: 56 bytes, `\n王\0茶🍵\nagain:王\0茶🍵\n王\0茶🍵:suffix\ntail\n\n`, SHA-256 `7D9DA73F35C250EC16E0CA4001B5C69A837219379234225633A8586DB29AE3CF`.
- Only the cold archive had the separately matched prefix `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)\n`. No extra application diagnostic. The argument printed `called` once, the borrowed value remained intact, and execution reached `end`.

Healthy redirected streams only. No forced short writes, blocked device, console encoding, inter-thread line atomicity, cross-stream ordering, test-harness failure handling or hosted claim. The separate generated-object unit for import selection, non-string refusal and module pruning was **not run**. Its future focused command is `cargo test --locked --offline -j 2 -p wang-aot --lib tests::win64_eprintln_requires_reachable_checked_text -- --exact`.
