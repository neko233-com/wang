# Verification: MSI major-upgrade scheduling

Measured source: `2e61a3bfbde4829a808185f423e3d92e25e6366f` (tree `470650465b931251b43d639917786a5e8f20a695`). The pinned WiX 5.0.2 [authoring parser](https://github.com/wixtoolset/wix/blob/v5.0.2/src/wix/WixToolset.Core/Compiler.cs#L6577-L6598) maps `afterInstallInitialize` to the standard `RemoveExistingProducts` action's predecessor. This is a source review, not a WiX invocation.

| Windows x64 check | Observed result | Raw stdout SHA-256 | Job record SHA-256 |
| --- | --- | --- | --- |
| `pwsh -NoProfile -File tests/msi-major-upgrade-schedule.ps1` | Two assertions passed: parsed transaction schedule with downgrades allowed, and exact prior normalized source after removing only the new attribute | `F1C241D288EAE94D94AFEDCF207088AAEF9C95F98FDF86379D2D14FFE70D0217` | `53260117D68D53B818025FF247D42559E59B106C4F5BAA2A752437DC40BCDD20` |
| `openspec validate schedule-msi-upgrade-rollback --strict` | Dedicated change valid | `C3AFB1C703B7B941FCAED0DFC32F791E4D10B1D3D572F11A2A10086354F8852E` | `C0FE5D650C49126B308F3B8A9E069A7D3032912B4AE2A0052759F46C33754017` |

Both checks ran once in separate Windows Jobs enrolled before execution, each with a 15-second deadline. Both returned 0, reached both stream EOFs naturally with zero active members, had empty stderr, and needed no forced stop. The initial runner stopped before admitting either Job because its PowerShell resolver selected an unreadable app alias; the approved replacement used the pinned executable of the actual running process. Source/tool manifest SHA-256: `9A8F1CE90DBB500B23CEBDC80497B5758649215AD359559F2B94446B8818BEC3`.

The checks read authored XML and OpenSpec only. No WiX, MSI database, payload, installer, registry, or PATH action was executed. No built action sequence or Windows Installer rollback was observed. Acceptance still requires verifying the actual package sequencing and observing prior-product restoration after a recoverable replacement fault in a disposable guest, separately from normal upgrade, downgrade, and uninstall. No crash, power-loss, or reboot atomicity is claimed.
