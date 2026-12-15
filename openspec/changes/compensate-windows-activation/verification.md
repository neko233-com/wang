# Windows activation transaction verification

Measured on Windows x64 at source `1e992823a8df55a2fe3dc346d35a1514adf5711f`, tree `7ce896fccb158d923f92c849157c9479a1b66eb3`. The Windows installer and tracked mirror were byte-identical (SHA-256 `1AEF713FC84D7C13782BB26F9A61487679C14CA8BDCD3FE3A1865CDAC1B775DE`). The focused fixture was `tests/install-activation-transaction.ps1`, SHA-256 `50FB6DD0F9A48E2CA7754FF3C429BD0A0A848170FAD75D56E0BE9E20DF4D1BC2`.

- **10/10** from one bounded `pwsh -NoProfile -NonInteractive -File tests/install-activation-transaction.ps1 -ScratchRoot <private-fixed-NTFS-directory>`. The fixture imported only the production filesystem/activation functions. It used real scratch NTFS junctions and inert named files, with an injected in-memory PATH adapter and no registry adapter. It verified shared entrypoint order, ordinary promotion and idempotence, restoration after promotion refusal, compensation after write failures for raw expandable/empty/absent PATH states, recovery diagnostics and preserved backup when the rollback was refused, retention of a separately changed PATH value, refusal of an unknown current directory, and exclusive lock refusal and reopening in scratch.
- **14/14** in `tests/install-offline-release.ps1` and **10/10** in `tests/install-release-checksums.ps1` after adapting their source-order assertions to the common activation helper. Both stdout files matched the original measured W69 fixtures byte-for-byte. Neither fixture ran the installer entrypoint.
- Dedicated offline `openspec validate compensate-windows-activation --strict` **passed**. The canonical `distribution` check was not included.

All four jobs enrolled before execution (25 seconds for the new focused test; 20 seconds each for the two compatibility checks and strict validator). Each exited 0, reached both EOFs naturally, and needed no forced cleanup. The three PowerShell jobs were empty at root exit. The strict validator had one unidentified transient member at root exit, then reached zero naturally. Stderr was empty and all fixture scratch directories were left empty.

| Receipt | SHA-256 |
| --- | --- |
| Focused runner `focused.ps1` | `B8DA3C6FD9F9048090F2A1B9F122096B17ABEE735E29E04AC69A0FC8DEAEB4BA` |
| Focused manifest `manifest.json` | `B949326DAFD7867F361C7ADE0ED62665682306BD451DC7E9BA38BEEBCB8A6B93` |
| Focused `focused.out` | `0C34AD2266A1F883AC0199361D0BDBE91E25F64309ADD3CB1AC8AB746E3F4093` |
| Focused `focused.job.json` | `82D0E92C67222DD5F7316DDAE6C5A195B0FF89F1D69CABA11B45BBA0273C2573` |
| Compatibility runner `focused.ps1` | `4B8DEFB28709A96E37DB2B883F5106D061F6E48B963B978DC2CC342B55B4CB9D` |
| Compatibility `offline.out` | `ACC80D2A089557EF10EBE257961CA3E6449FC4F7462E1FC517304013DFE0D80D` |
| Compatibility `offline.job.json` | `F693263BBD783605D598467DA4AEFFD067E7A46CC7168796AAB59F55B5794783` |
| Compatibility `online.out` | `1A6E84985D165563BF988D640EF7A1C6A6F7B2FB2AC7722A8FC6F7410CC7D657` |
| Compatibility `online.job.json` | `3D50999F7CC82F8818035129AB03BA6F774877DD3984C75849A417661569B878` |
| Compatibility strict `change.out` | `753AB92FACC0DEDF8AD1AB4B364312366CA002EE676BBB250C737C358B17DA28` |
| Compatibility strict `change.job.json` | `2693240CBDFE59E886425AD711025EACE177EB3815FF84A10FD5E93847FEA0BD` |
| Compatibility `tools.json` | `288ABA0E74ADC7DF863E6FAFE63530EB685CD605A10FB41BEE1563F0C48B5694` |

This proves the scratch filesystem transitions and the simulated persisted-PATH compensation, not host registry behavior, cross-user/global lock coverage, desktop notification, a new shell's executable resolution, an actual install/upgrade/rollback/uninstall, or an OS-wide transaction. No top-level installer, production registry or PATH adapter, payload, MSI, WiX, network, or site deployment ran. A disposable Windows guest is still required for real installation and shell evidence.
