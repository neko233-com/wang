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
cl.exe /nologo /W4 /WX /utf-8 /O2 /TC /std:c11 /Iexamples/embed tests/embed-record-migrate.c "/Fo$work/host.obj" "/Fe$work/host.exe" /link $lib
& "$work/host.exe"
```

Expected exit 0 and a single line: `WNGR1: two explicit adjacent migrations and strict read controls passed`.

The caller invokes 1→2 and 2→3 separately, comparing both outputs with fixed little-endian bytes, including UTF-8 and an embedded zero. It checks exact sizing, short buffers, the untouched suffix, explicit import, source globals, existing handles and strict preflight. It rejects same/null engines, the automatic 1→3 shortcut, downgrade, mismatched seed, conflicting retirement type and a rename-only migration. An earlier record that still passes ordinary import cannot replace the exact source for a newer step. Two valid records with separate 512 KiB last fields must each import but their combined payload must be refused. This is not arbitrary historical migration, file persistence or version provenance.

## Windows x64 receipt, 2026-12-15

Source `ffdeb8a78f7ab279e38356c8f3016d1fffaa775a`, directly on `49e770beaeece39bd4354d1114af33b3aa7b9c9b`. All 13 changed blobs matched the isolated patch. One locked, offline dev build of `wang-embed` (debug info level 0, opt-ins off) produced the following AMD64 DLL and import library; the compiler paths, depfile and timestamps matched the private checkout. The C program was linked against a byte-identical local copy of the import library. The matching DLL was in the host executable's own directory, and both images were hash-checked before and after execution.

| Artifact | SHA-256 |
|---|---|
| `wang_embed.dll` | `0C6B19AC236466E7AE97DCAC6C8C672CA81282183AAB2FBBC28D6CCAEFA0AA26` |
| `wang_embed.dll.lib` | `48BA43D302C785953EF5C54696A0CCC562FC1CF4D8783CC9150C2D7EC90397D9` |
| Independent MSVC x64 C host | `DF7C85EB480BD9E07ED3C34BD077E126228AF5D9E1DA336AAE89D6EFFE578283` |
| Host stdout, 73 bytes including CRLF | `A5B218077D399D82F6D0BB15EC2C16D14D182D24F2F7693B4F328F19F5BB8F8F` |

The C host ran once (PID 31776, 15-second limit), exited 0, wrote no stderr and printed exactly:

```text
WNGR1: two explicit adjacent migrations and strict read controls passed
```

The host compared both adjacent results to the fixed bytes above and exercised all refusal and state checks. It made two separate calls for the two steps, not a single automatic multi-version conversion. The 512 KiB fields in two valid inputs would exceed 1 MiB when combined; that rejection left the output and size sentinel untouched. No file persistence, user-defined migrator, arbitrary caller-pointer validation, old binary, full-suite or non-Windows coverage is implied.

The build root (PID 53608) exited 0. The first C command (PID 91120) returned 2: before `/link`, `/TC` treated the import library as C text. The command above corrects only the linker argument placement; the DLL, library and C source were unchanged. No host was executed on that attempt. The corrected build (PID 40812) exited 0. Each of the three build Jobs still had one unidentified member after an eight-second grace period; only the respective private Job was stopped, and each was verified empty. The host Job drained naturally. The change (PID 98376) and `portable-records` spec (PID 94312) both passed strict validation. Every root was waited and all eight bounded Jobs, including the two OpenSpec metadata commands, reached zero active members.
