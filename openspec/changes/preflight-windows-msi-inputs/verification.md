# Local Windows MSI input verification

Measured on Foshan Windows at source `f464cb6ccc27622f489f72524ab5428d88e8fb7f`, tree `1a009e0a67c00f2965856941a2fb776ae5d08118`. SHA-256: `scripts/build-msi.ps1` `D9756A9C3A063271374DE9F41BABE1FD7F9BE7EC714E794A47FABE3590157DF3`; `tests/build-msi-inputs.ps1` `0BF70CC45334EBD638D6E454603CA517FE13EC72F1B25046697D4DEF1F362FDC`.

`pwsh -NoProfile -NonInteractive -File tests/build-msi-inputs.ps1 -HeaderOnly -ScratchRoot <private-empty-directory>` passed 10 checks in one run. The test inspected the production script's AST for the shared gate, fixed file names and roles, target-specific ARM64 default, and preflight return before any Cargo, WiX or output creation. The read-only entry rejected a missing explicit source. Two inert header-only data samples verified x64 EXE and ARM64 DLL classification and the same-stream digest. Six isolated read-only controls rejected a bad PE offset, PE32 instead of PE32+, both swapped roles, a truncated optional header, and a missing file. The fixture's scratch was empty afterward.

`preflight-windows-msi-inputs` and the canonical `distribution` specification both passed offline strict validation. All three Windows Jobs enrolled before execution. Roots 122044 (fixture), 128960 (change), and 117172 (specification) exited 0 with both streams at EOF and zero active members naturally. Stderr was empty and no process needed forced cleanup.

| Receipt | SHA-256 |
| --- | --- |
| `focused.ps1` | `9E3A8BC992BFBD02F4A25B72C089F187B8E1EE08B2AA507F48E4EA151E943618` |
| `focused.out` | `D15F2B2E76710A5777F3C41C38FBB6529DF18088D6ECA0A8CE03D29386CE402D` |
| `focused.job.json` | `DAD4C0351E91921FA19C9D68D0F67D950B059F17BF0DF61B18DAEA948A5786C2` |
| `change.out` | `4DFDEE5DA421E6769B357E775D023E3B79C3840A3B9530B87094C9B3B54AD6F1` |
| `change.job.json` | `A0D585F7AA00EDECEABE6A9280CE33DA251D1AE91967FF925557E7F72881DE0B` |
| `spec.out` | `2A7A30A058E97EECD9F8EE05644A64EED806101DBFF2E04CB334A9D01A87BE92` |
| `spec.job.json` | `DB29209C2454A57DD7AA60C46C9BB51CA887E44041B2A888E6F0C12C63E51294` |
| `tools.json` | `F0938D28514E85235CCFBD4B0EE170E1A4DFB93E30C1D0AC79757FCAA52390BB` |

The real x64 `wang.exe` and `wang_host.dll` pair was not verified. No CLI, DLL, ARM64 executable, WiX, MSI or installer was run; no PATH or site changed. The path-omitted input receipt is not a signed artifact, runnable-image check, same-source proof, or proof of bytes inside a built MSI. Real input-pair verification, actual WiX output, and a separate install/PATH/rollback/uninstall lifecycle remain pending.

## Real same-source x64 input pair

The checked script above was run once more in its explicit read-only mode, this time against the real x64 pair from W68 source `af424038e6ff1bead72aae86dd0700e74402ddf2`, tree `7563371d51518d7f4d367aee1400989f4609eb24`. The script itself stayed at `f464cb6ccc27622f489f72524ab5428d88e8fb7f` with the exact digest above; the build source and the verification-script source are distinct.

One successful offline Windows x64 Cargo invocation explicitly selected `wang-cli` and `wang-host`. Raw Cargo JSON recorded fresh compiler artifacts, not test harnesses, for the candidate's exact two manifests. Copies in the private input directory matched both frozen products and the actual compiler-unit outputs. Each compiler-unit dependency rule names its corresponding output and primary Rust source. The similarly named top-level host dependency file describes the static `wang_host.lib`, not the DLL, and was not used as DLL provenance.

| Role | Input | SHA-256 | Actual compiler-unit dependency SHA-256 |
| --- | --- | --- | --- |
| AMD64 EXE | `wang.exe` | `DBCB35E250B98DAEE30E38927F4DF13A1B22038A10CB9C387F4C0416832A8C82` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| AMD64 DLL | `wang_host.dll` | `0EF6DEE047945165090DF54388384F731CA2960756878143AA5D46B10A2F1017` | `B9D3CA201D1236CC6130A18F3ADC0666BA7A23152BA94D47965B9EDA2B10F3A8` |

`pwsh -NoProfile -NonInteractive -File scripts/build-msi.ps1 -Arch x64 -SourceDir <private-pinned-inputs> -Version 1.0.0 -PreflightOnly` returned exactly one path-free `wang-msi-inputs/1` JSON line: target `x86_64-pc-windows-msvc`, version `1.0.0`, and both input names, roles, machine values `0x8664` and digests above. The guarded Job enrolled process 65576 before execution and exited 0 within 809 ms of its 15-second cap, with both streams at EOF, no stderr, and zero active members without forced cleanup. Scratch remained empty and neither input changed.

| Receipt | SHA-256 |
| --- | --- |
| `build.out` | `8AF55DA23FE6F399EE001262916DE469B1E1820B5B2B9B98FAE29E468F379890` |
| `build.job.json` | `5118DDED286DBB8F4B1FE0276BCB6F8D5DA707FDDCD16E3C5CED501A61CAD364` |
| `prep-pins.json` | `4688167B32CD47FA02054357EC5DA261F8A1742E1E8528F54AD551EDB0FA8D41` |
| `actual-pair.ps1` | `3EAE72C41F340AC299AA00C4933DC44084C0C225A750E1B8159FB350274768A8` |
| `actual.start.json` | `3B9B082BE8FF54DCADBD2FA290CB3012BDDB419C049BAFC182CA2A4424897DDA` |
| `actual.out` | `76818FB99511EB19AC3131A5FD9A1AEA2CB763149A7968495CA1CD876C72553E` |
| `actual.job.json` | `B3D683AD6FB44B1F90D3768DA8810E2DF33F50879A6004C9B5E409F84FA9DEA6` |

This closes only the real-pair input check left pending by the header-only round. Neither payload ran; no WiX, new MSI, installation, PATH change, network or site action was attempted. The receipt is not a signature, package-authenticity result, runtime proof, or production distribution or lifecycle sign-off.
