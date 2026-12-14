# Managed callback and admission probe

Use a Windows x64 MSVC developer shell with PowerShell 7.4+ and the ordinary nonexperimental build. Use the project's bounded local runner to isolate commands in owned jobs. Give each PowerShell probe a fresh process: the DLL resolver belongs to the test assembly and the selected DLL remains loaded until that process exits.

```powershell
cargo build --locked --offline -j 2 -p wang-embed
$root = $PWD.Path
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$current = (Get-Item -LiteralPath (Join-Path $target 'debug/wang_embed.dll')).FullName
$work = Join-Path $root "target/embed-managed/$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $work
$stub = Join-Path $work 'abi2-control.dll'
cl.exe /nologo /W4 /WX /utf-8 /LD /TC /std:c11 /Iexamples/embed tests/embed-managed-callbacks/incompatible.c "/Fo$work/abi2-control.obj" "/Fe$stub" /link "/IMPLIB:$work/abi2-control.lib" /EXPORT:wang_embed_abi_version /EXPORT:wang_embed_init /EXPORT:wang_test_init_count
pwsh -NoProfile -File tests/embed-managed-callbacks.ps1 -Library $current -Case Current
pwsh -NoProfile -File tests/embed-managed-callbacks.ps1 -Library $stub -Case Incompatible
```

- The real DLL receives ordinary in-memory Wang code. The probe observes actual integer callbacks, distinct case-sensitive names, two engine instances, missing-function diagnostics, diagnostic clearing, 64 replacements and double disposal. Collection checks run only on the new wrapper, at idle, using separately allocated targets and non-inlined helpers. Reachability, not RSS or a collection deadline, is the contract.
- Rejected native registration is covered only by the production managed slot transition with `accepted=false`. A live v1 instance with a prevalidated nonempty name does not normally return such an error. Invalid managed inputs never enter native registration.
- The separate mismatch control advertises version 2 and counts any accidental initialization. It must return a version-specific refusal and zero initializations, not just a missing-symbol error. It never creates an engine.
- This is a Windows managed/native probe, not a Unity, IL2CPP, independent SDK build, concurrent binding, forced unload, or multi-platform acceptance test.

## Windows x64 receipt, 2026-12-15

Source `2ebe6ae6e42bd973808398be5ed2752748525615` on `1d1f9a0b3dbc03cfd0b252e468ded0e16af2072b`. The host probe used PowerShell 7.7.0 / .NET 11.0.0 with Roslyn, the checked-in wrapper and an absolute-path library resolver. Both approved runs used a fresh process and isolated working directory. No old wrapper was loaded.

| Component | SHA-256 |
|---|---|
| Current `wang_embed.dll` | `D1E80F33AD7F4C4E1C23DFB52F000BA300A5786C492FCA110A31FCDC3C3F71D5` |
| Inert x64 ABI 2 control | `24E38D3F9E4DEB14715B8452D59147D6C36982FB52FD88ECAC43B04B7B13B51B` |

The single offline debug-info-free dev build compiled the current checkout (PID 40900, exit 0). Cargo named `wang_embed.lib`, not the DLL, as the dependency file target. The copied DLL was matched by the crate's compile path, that dependency list, output directory, job timestamps and SHA-256; no second build. The first control compilation (PID 78904) failed with C4819 under code page 936 and `/WX`. With `/utf-8` it passed (PID 96260). All three roots were waited; each still had one unidentified private Job member after eight seconds. Only its own Job was stopped and rechecked at zero. No AOT assets were required.

| Probe | PID | Result |
|---|---:|---|
| Current | 68916 | `managed v1: two engines, 64 replacements, names, diagnostics, failure state and disposal passed` |
| Incompatible | 95456 | `managed v2 control: mismatch refused, init count 0` |

Both exit codes were 0, both stderr streams were empty and each Job already had zero active members at root exit. The real case asserted five integer callbacks, two diagnostics copied during callbacks and no diagnostic after removal. Weak references to **67 registered function targets** and **3 diagnostic targets** were dead after replacement, clearing or disposal. Four more targets for invalid names were never registered and were not retained. Collection checks used non-inlined helper boundaries with the managed engine wrappers still alive. The status-rejection branch is a separate managed-only check, not an observed failure in the native v1 registry.

The first detached PowerShell launch (PID 96728) exited 0 with empty output and is **not** a passing probe. A detached fixed-string check (PID 49868) also produced no streams or file marker. With the original redirected, suspended-before-Job-enrollment runner, that check produced both streams and its marker (PID 70744); only the two explicit results above count. All roots were waited, with zero active members at final Job close. Both the change and `engine-runtime` specification passed strict validation (PIDs 23472 and 71348).
