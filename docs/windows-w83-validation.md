# W83 Windows x64 local verification

Frozen product snapshot: `52d4ca9021e466763467c6abf574192b3d730d82` (tree `f873db796623e70c895ac06c9fdffd5fdebba2c2`) on Foshan. Six independently developed changes were combined before validation. Targeted Windows only: no full regression, actual installer, cross-platform testing, or GitHub Actions.

## Frozen build

One locked, offline CLI/Host/Embed build with two Cargo jobs compiled the shared stock. Its actual Cargo process returned 0 and both streams closed. The single positively identified compiler helper that remained inside that build's Job was reaped separately; the first build is not labeled natural. Independent confirmation exited naturally, recorded five fresh cache events, and matched the frozen bytes. Original receipt SHA-256 `861BA1F87C188AD280687ACA8DF925134E0BAA0EAD0AFA8B5E54F8330BC8153B`; confirmation `72811F72CE3BD690BCC5B92BE9161BBCBEC677E19A2597D491E53CA9F95B6878`.

## Scoped Rust and editor session

One `cargo test --no-run --locked --offline -j2` for the specified Core, AOT and CLI targets prepared three authentic Windows harnesses. The actual compiler returned 0 with both streams closed; its single known owned compiler helper was reaped separately. Only five exact tests ran (Core 2, AOT 2, CLI 1), all naturally with empty stderr and zero remaining Job members. The four Core/AOT tests cover the captured Bool task certificate, ordered checked CopyWithin operands, bounded direction-aware word copies, and checked finite literal emission with one dynamic control. The CLI test drove the existing framed editor transport in-process: two same-name workspace members, two cache hits while unchanged, one unchanged-member hit and one recheck on an ordinary edit, precise Unicode diagnostic coordinates, then complete recovery and restoration. The test does not launch a Wang program or build native output. Aggregate receipt SHA-256 `7EEEB26D366F77C9EF2FAD3F0302A9ACF90F3B357702E475B4350F14F6ECF067`.

## Ordinary Wang programs

Four ordinary programs each ran from source VM, an isolated ABI 2 archive without the original project files, and a separately launched real default Win64 executable. Archive preparation and Win64 linking were checked separately. The natural application Jobs exited 0, closed both raw streams, and left no live members. The Bool runner's original source preflight accepted only detached HEAD and stopped before starting any Job; its private named-worktree correction leaves the exact same frozen candidate and all original oracle checks.

| Program | Exact stdout bytes in each route | Receipt SHA-256 |
|---|---:|---|
| Checked ordinary and linked Bool task failure, followed by a successful worker and caller | 66 | `44B52AEFBFED521472099B4F1536C8986470762A2A14C7A83EFAE833DF65F86E` |
| Exact finite Float64 text literals and exactly-once ordinary dynamic control | 23 | `40FBB6341633079687D44E6538571AA4427FBDF35DA754CBAEF24790B6D0781A` |
| Bounded pure Wang layered hit picking, stable ties and whole input budget | 21 | `168290A1C173D1174CC0DE8D2A342A8F5F3162451BAE6384FF4FF3F4438128D7` |
| Packed float32 write-window CopyWithin, preserving overlapping raw words in both directions | 229 | `B3D062EE0FBBB2A221C45B135663514A4884EA6447FDBDB0F398E8F5A27FB26C` |

The Bool worker's two expected assertion reasons were separately checked on stderr; the main exited normally. The candidate does not change hosted or arbitrary task captures. Float64 covers the checked finite literal cases only, not general dynamic parsing parity. Layered picking is a game-data consumer, not a renderer. CopyWithin is bounded same-owner write-window movement, not arbitrary aliases or a general allocation measurement.

## Managed lifetime

The checked C# wrapper now exposes explicit retained nested values using the existing native API. Actual installed Roslyn compiled the same-source fixture offline, then the Windows x64 .NET 11 host ran it with the exact independently confirmed W83 DLL. After releasing both parent objects, the fixture read and mutated the retained child. Its surviving alias still saw the update after another retained child handle was released; the remaining values and engine were then disposed. Each process exited 0 naturally with both raw streams closed and zero remaining Job members. The hosted application's output marker was `WANG_DOTNET_NESTED_RETAIN_PARENT_RELEASE_OK`; stderr was empty. Receipt SHA-256 `65E578283A12175A636D44B63E8C2E391522BBC8C390EF3F86CAECC44C49DCDB`. This is not standalone .NET SDK, Unity/IL2CPP, mobile, or installer proof.

## OpenSpec

Only the local workspace editor-session and checked packed-window CopyWithin changes passed local strict validation. Both jobs exited 0 naturally with empty stderr, both raw streams closed, and zero remaining Job members. No canonical or repo-wide validation. Result SHA-256 `8650F2359CAF128FC48E8EAA3D99A093C6E48035C6707DDB37348458437115BB`.

## Still open

This increment does not close the full Task lifecycle, wait authority, general flow/type and dynamic conversion contracts, general ownership, all editor rebuilds, or Windows production gates. Complete the remaining Windows implementation and required refactors before the full Windows run and then Linux, macOS, iOS and Android acceptance.
