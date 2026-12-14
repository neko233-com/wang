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
cl.exe /nologo /W4 /WX /LD /TC /std:c11 /Iexamples/embed tests/embed-managed-callbacks/incompatible.c "/Fo$work/abi2-control.obj" "/Fe$stub" /link "/IMPLIB:$work/abi2-control.lib" /EXPORT:wang_embed_abi_version /EXPORT:wang_embed_init /EXPORT:wang_test_init_count
pwsh -NoProfile -File tests/embed-managed-callbacks.ps1 -Library $current -Case Current
pwsh -NoProfile -File tests/embed-managed-callbacks.ps1 -Library $stub -Case Incompatible
```

- The real DLL receives ordinary in-memory Wang code. The probe observes actual integer callbacks, distinct case-sensitive names, two engine instances, missing-function diagnostics, diagnostic clearing, 64 replacements and double disposal. Collection checks run only on the new wrapper, at idle, using separately allocated targets and non-inlined helpers. Reachability, not RSS or a collection deadline, is the contract.
- Rejected native registration is covered only by the production managed slot transition with `accepted=false`. A live v1 instance with a prevalidated nonempty name does not normally return such an error. Invalid managed inputs never enter native registration.
- The separate mismatch control advertises version 2 and counts any accidental initialization. It must return a version-specific refusal and zero initializations, not just a missing-symbol error. It never creates an engine.
- This is a Windows managed/native probe, not a Unity, IL2CPP, independent SDK build, concurrent binding, forced unload, or multi-platform acceptance test.
