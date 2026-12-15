# Local offline Windows release verification

Measured on Windows x64 at source `4bbc5ffb65b651c67f147d0c54c769e2eafd96a6`, tree `9470dcb6ec360ad8705f9c78ec6f9f297f164605`. SHA-256: byte-identical `scripts/install.ps1` and `site/install.ps1` `0DFDD3345594AE914F29D630AD860D01536938EAAA3FA7EE5ED62E074F4FCDD7`; `tests/install-offline-release.ps1` `033E0485320E9FAF8780334680B3AD7F5A0C4A78E5EBC2401E3A4C148E157E18`.

- `pwsh -NoProfile -NonInteractive -File tests/install-offline-release.ps1 -ScratchRoot <private-empty-directory>`: **14/14**. Static extraction of the actual helper definitions and the shared checksum/extraction/publication order, two exact versions with distinct inert bytes, validation of the entire local table, exact selected entry and digest, refusal of unavailable or malformed inputs, and new-version publication of inert named files in scratch without activation or overwrite.
- `pwsh -NoProfile -NonInteractive -File tests/install-release-checksums.ps1 -ScratchRoot <other-private-empty-directory>`: **10/10**. The unchanged online fixture still exercises the existing source order and nine mocked checksum outcomes. Its complete stdout matched the previous scoped receipt byte-for-byte.
- `openspec validate select-offline-windows-release --strict`: **passed** with the pinned local tool in offline mode. The broader canonical `distribution` check was not run in this gate.

All three jobs enrolled before execution with separate 20-second limits. Each root reached exit 0, both output streams reached EOF, stderr was empty, and the job emptied naturally. Both PowerShell jobs were already empty when the roots exited. The strict validator had one transient member in its job at root exit and then reached zero without forced cleanup; its identity is not inferred. Both fixture scratch directories were empty after execution.

| Receipt | SHA-256 |
| --- | --- |
| `focused.ps1` | `AADF82E7996ADF6C6420C300C8FFE51768AC67B4DBBECE92C6954827AC356319` |
| `offline.out` | `ACC80D2A089557EF10EBE257961CA3E6449FC4F7462E1FC517304013DFE0D80D` |
| `offline.job.json` | `CB110BF83DECAFA47B97C36E539D34E2705F56BBE87873512B15696D09F86692` |
| `online.out` | `1A6E84985D165563BF988D640EF7A1C6A6F7B2FB2AC7722A8FC6F7410CC7D657` |
| `online.job.json` | `953DE802CBAF626CD2EA3A3B8F2D6A12C93D773F0EC73B98EBAFEB8CAA25E81B` |
| `change.out` | `8C59F0350C7AADC1CAC82F3BA3736ECEB31234F5F0481B63632C0A6D37E66925` |
| `change.job.json` | `DF267C1EEC6FE4C3BF1E4066C268FDE14CA711D2154DD6E775D429413A3AD361` |
| `tools.json` | `BA2A9EEBEFA623E5F4880DAA47FA862A91C16D03A8C8FBDFA31AB1465696B9B0` |

This is source-order and helper evidence, not a real MSI result. The installer entrypoint and its site mirror did not execute; no release endpoint, token, payload, WiX, Windows Installer, current junction, machine or user PATH, registry, or deployment was used. Checksum validation does not authenticate external packages. Real extraction and activation, a new shell's command resolution, upgrade/rollback and uninstall still need separate isolated Windows evidence. The implementation does not provide an OS-wide rollback when a later activation operation fails.
