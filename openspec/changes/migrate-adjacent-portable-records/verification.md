## Focused Windows x64 gate

Use a Windows x64 MSVC developer shell and explicit local paths. Run each step with the repository's bounded external Job supervisor and preserve the DLL hash, host hash, stdout, stderr and exit status. No network, prior executable or customer records are required.

```powershell
cargo build --locked --offline -j 2 -p wang-embed
$root = $PWD.Path
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root 'target' }
$work = Join-Path $root "target/record-migration/$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $work
Copy-Item -LiteralPath (Join-Path $target 'debug/wang_embed.dll') -Destination $work
$lib = (Get-Item -LiteralPath (Join-Path $target 'debug/wang_embed.dll.lib')).FullName
cl.exe /nologo /W4 /WX /utf-8 /O2 /TC /std:c11 /Iexamples/embed tests/embed-record-migrate.c $lib "/Fo$work/host.obj" "/Fe$work/host.exe"
& "$work/host.exe"
```

Expected exit 0 and a single line: `WNGR1: two explicit adjacent migrations and strict read controls passed`.

The caller invokes 1→2 and 2→3 separately, comparing both outputs with fixed little-endian bytes, including UTF-8 and an embedded zero. It checks exact sizing, short buffers, the untouched suffix, explicit import, source globals, existing handles and strict preflight. It rejects same/null engines, the automatic 1→3 shortcut, downgrade, mismatched seed, conflicting retirement type and a rename-only migration. An earlier record that still passes ordinary import cannot replace the exact source for a newer step. Two valid records with separate 512 KiB last fields must each import but their combined payload must be refused. This is not arbitrary historical migration, file persistence or version provenance.
