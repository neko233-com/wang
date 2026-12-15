# W70 final-source Windows MSI input preflight

Measured at Wang source `f2378869e656d5541093773aacf7d1b333ac3302`, tree `dac6a12c73ae92079403b12e6136bd2a36ba3433`. This is a new measured pair, not the earlier W68 artifacts. Both products came from the same guarded offline Windows x64 Cargo build selecting `wang-cli` and `wang-host`. The raw build stream identifies the exact two manifests, a fresh normal `wang` bin and a fresh normal `wang_host` cdylib, not test harnesses. The active package script came from the identical frozen source (SHA-256 `D9756A9C3A063271374DE9F41BABE1FD7F9BE7EC714E794A47FABE3590157DF3`); version `1.0.0` was read from its workspace manifest.

| Input | Selected role / machine | SHA-256 | Actual compiler-unit dependency SHA-256 |
| --- | --- | --- | --- |
| `wang.exe` | EXE / `0x8664` | `0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| `wang_host.dll` | DLL / `0x8664` | `15402DD1D5BC62B50DA64F9D1E7BA42600A5DC2EBEB7FE44A4BEFE5CEF879A27` | `B9D3CA201D1236CC6130A18F3ADC0666BA7A23152BA94D47965B9EDA2B10F3A8` |

Each dependency rule names the corresponding compiler-unit output and primary Rust source. The physical unit files, Cargo-emitted outputs and two frozen input copies matched their respective hashes; unit and output timestamps were within the original producing Job. A same-named top-level dependency file for a static archive is not DLL evidence.

`pwsh -NoLogo -NoProfile -NonInteractive -File scripts/build-msi.ps1 -Arch x64 -SourceDir <private-pinned-inputs> -Version 1.0.0 -PreflightOnly` returned exactly one path-free `wang-msi-inputs/1` JSON line for `x86_64-pc-windows-msvc` with the two roles, machine values and hashes above. The PowerShell process joined the Job before execution, exited 0 in 772 ms within its 15-second limit, reached both streams' EOF, and the Job emptied naturally without forced cleanup. Stderr and scratch were empty, and the input bytes were unchanged.

| Receipt | SHA-256 |
| --- | --- |
| Producer `receipt.json` | `90FF1D6B073FBCEDA02EFDC48532C94EE246DA1C2BE2BF65C8284EAAC3B896B6` |
| Producer `build.out` | `6612E9C6F68008750D2F835BB4CADEF68D00521494359784B949815F6A7F070D` |
| Producer `build.job.json` | `C8B62680940CA637E02B141923131C4CD24F80CD259BA2E666D6469769511A8C` |
| Producer `cargo-wang_host-artifact.json` | `9B7D38DC9E25E6E088E2ED813F966604BFAAE7A7607BA9EB8A41109DC49C2BDE` |
| Preflight `prep-pins.json` | `7D080728B34AE2CC1A54786ECA4FD9B226FF2A3CEB60E246F0D3F33A9F0E1C62` |
| Preflight `actual-pair.ps1` | `3A2EF7978E4DE41504FB1ECFC039EF9027CCF13CAE6A3323E963FDC461FB62E9` |
| Preflight `actual.out` | `EE0D5909A18E24FDDB7D39FB2C60708212B565DBEDFBB52964D04088A9E3F868` |
| Preflight `actual.job.json` | `BEE67A159982EC9E4CD69B1993D780F36D8A4B7836215794774B1F22A38077F4` |

Only input identity, PE format/architecture and file roles were checked in the preflight. Neither payload, WiX, MSI or installer ran, and no network, signature, registry or PATH operation was involved. A separately authorized real MSI and disposable guest remain necessary for package-content, installation, first-shell, rollback or uninstall evidence.
