# Verification

NEKO233 Windows x64, detached base `06cd5d7`, local MSVC with locked offline dependencies and installed .NET 11 SDK.

| Check | Result |
| --- | --- |
| `cargo test --locked --offline -p wang-core --test f4_hot_host_effects --test f4_hot_publication --test hot_transactions --test hotswap` | 18 passed; final focused rerun after adding the declaration-source assertion also passed |
| `cargo build --locked --offline -p wang-cli -p wang-embed` | Passed |
| `pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1` | Passed with explicit load of the rebuilt DLL and four freshly compiled archives |
| `openspec validate defer-host-effects-until-hot-commit --strict --no-interactive` | Passed |
| `openspec validate hot-reload-modules --type spec --strict --no-interactive` | Passed |

Before the fix, rollback left the old Rust VM state but the bound host had already recorded `112`. The independent Windows .NET/P/Invoke smoke likewise observed one registered host invocation with `213` even though `HotReload` failed. With the guard, each rejected VM candidate returns the stable diagnostic pointing to the checked extern declaration and leaves the installed v1 pointer, hot value 12, reload count and host sequence intact. The following compatible candidate skips both a preserved initializer and an untaken callback branch, then publishes 20 from its committed entry. First and explicit cold loads still invoke a host callback from initialization.

The rebuilt DLL's real .NET host had zero invocations after rejecting the provisional archive. The same committed v2 engine then explicitly called `publish`, which produced exactly one invocation with value 14; ordinary cold load still reset the hot counter and produced 101 on the next bump. This is not a claim about DLL imports, unrelated builtins/I/O, native plugin replacement, Unity or other platforms. No repeat of the full workspace suite was run for this isolated change.
