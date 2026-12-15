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
