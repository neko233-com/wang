## Focused Windows x64 verification

With the same current official runtime objects used for the default CLI, both experimental opt-ins and `WANG_AOT_CC` unset, run this one target inside a bounded local Windows Job:

```powershell
cargo test --locked --offline -j 2 -p wang-cli --test scalar_text_reads -- --nocapture
```

The test builds one ordinary AMD64 PE from the checked-in fixture and checks its pack target and PE runtime retention. It runs the source and that same image at 1024 and 2048 iterations. Every process uses the existing pre-entry Windows Job supervisor, a private directory, explicit handles and a 20-second limit. A timeout, surviving descendant, missing status or nonzero exit fails the test.

The expected checksum per round is the sum of sixteen distinct powers of two, 65535. This includes the hot path `state == "idle" || event.StartsWith("move:")`. Each result line is followed by a zero poll count (the skipped right-hand side must stay skipped) and five unchanged `猫abc` lines (original, alias, field, identity function result and text recovered from bytes). The loop's text inputs remain under 256 bytes. Only the PE receives `WANG_AOT_MEMSTATS=1`: `alloc_n` must rise, `free_n` must be positive and `alloc_n - free_n` must remain equal without underflow, i.e. the allocation and free event deltas are equal and positive. This compares two logical event balances, not a bound on RSS or the arena high-water mark.

No previous binary or unverified mixed runtime is part of the test.

## Windows x64 receipt, 2026-12-15

Source `f6fae6eafa583616721d92f2ec752e7440ef8ea6`, directly on `2c5d67b2701eceb7044971f7d44f855270cb8fe1`. All ten changed files matched the isolated patch byte-for-byte. The single targeted Cargo command above passed `fresh_scalar_text_inputs_balance_without_retiring_aliases` (1/1). The four existing runtime object hashes matched the prior verified set; no objects were regenerated. The dev and test profiles used debug info level 0.

- CLI SHA-256: `32C2791412A12B46B8F675CCC26A297914BC2C601719F2611155287989CF800D`. The same build's CLI and its dependency-side image matched. No second build was used.
- Generated AMD64 PE SHA-256: `94D9308F2F4416B99F052C974120E994CFD52303F479BB8C5F00970F17228D67`. Both samples used this one image.

| Iterations | Checksum | alloc_n | free_n | Difference |
|---:|---:|---:|---:|---:|
| 1024 | 67107840 | 90135 | 90115 | 20 |
| 2048 | 134215680 | 180247 | 180227 | 20 |

The two increases were both **90112** events. The 20 outstanding events are not claimed to be zero, a byte count, RSS or proof that other code paths cannot leak. No pre-fix executable was run.

The complete source and PE stdout matched the independent UTF-8 oracle at each size. Each line, including the last, ends in LF:

```text
67107840
0
猫abc
猫abc
猫abc
猫abc
猫abc
```

```text
134215680
0
猫abc
猫abc
猫abc
猫abc
猫abc
```

- 1024: 46 bytes, SHA-256 `AE5B156DA4C1DD1CB3FF0A6472ADB8FFF489C2FE6BC0E98062E26416C465A6EE`.
- 2048: 47 bytes, SHA-256 `F55195B651C7D15DD81D00F37350FB763CD59DE480DF9073999B83A067719436`.

The five inner Jobs (build, two source executions and two PE executions) exited successfully without supervisor issues. The external Cargo root (PID 17636) exited 0 and was waited. One unidentified member of that private outer Job remained after an eight-second grace period; only that Job was stopped and verified at zero. This was not a natural outer-Job drain. The change and `gc-memory` specification both passed strict validation (PIDs 33232 and 44512). No cross-platform, full-suite or exceptional-path result is implied.
