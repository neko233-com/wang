# Focused verification plan

This is a joint integration candidate. The checker introduces a distinct input variant which must be consumed by both the VM and Win64 lowering. A checker-only commit is not a runnable release. Local formatting and OpenSpec validation are not execution evidence.

Use the integrated worktree on Foshan with the coordinated bounded Cargo runner, one capability at a time. Each invocation must have its own deadline, process-tree cleanup and wait. The following are the **arguments** for that runner, not a full regression instruction:

```powershell
# Default build: leave WANG_P01_TYPED_ASYNC unset in the process environment.
cargo +stable test --locked --offline -j 2 -p wang-core --test checked_async_child
# Isolated typed build: child process environment WANG_P01_TYPED_ASYNC=1.
cargo +stable test --locked --offline -j 2 -p wang-core --test checked_async_child
openspec validate check-ordinary-typed-async-child --strict
```

The selected group checks exact qualified starts and operands, one stop site, three signed payload descriptors, int32 extrema and division syntax, channel observation, an existing explicit unit continuation and rejection variants. The default build explicitly rejects the new typed example. See [the exact 29-file in-memory fixture filter](../protect-async-worker-results/verification.md) for the retained unit inputs. Do not count a successful source check as VM/PE scheduling, cold archive or throughput proof. Integrated results belong to the coordinating checkout.

## Foshan Windows x64 integrated receipts — private activation only

- Combined source `295dcde3beca7a8524e68ce137c5bc109f97f21c`. The reviewed runtime COFF built with MSVC SHA-256 `666df4c32d607498c63ed7aaab6dc9f905494fa5dca30a5658713b9edaa466f6`.
- With the compile-time guard enabled, targeted checker (4), archive (3) and VM/scheduler (4) tests passed. The same fixture ran as source VM, cold ABI 3 after moving the source away, and actual default self-linked Windows PE: raw normalized stdout `7\n` in all three. A known flag-off CLI rejected the emitted ABI 3 before parsing or installation.
- The same source rebuilt without the guard: scheduler 3 passed and 1 expected guard-only test ignored, archive 3 passed, real generated ABI 2 produced `7\n`, and emitted experimental ABI 3 was rejected. Legacy join/workers still passed on source VM and default Win64 PE; 128 parked frames left actual thread identities unchanged in each mode.
- Additional tests-only SHA `1f1f77d3c6bfe0ce5750865bccbb5d9eb52b79a1` adds and passes three guarded CLI regressions (signed extremes/order, child failure delivery and parent error, explicit hosted refusal) and one AOT proof (reject substituted producer/binding/site). Each owned process was reaped; no new Wang process remained.
- No whole-repository or cross-platform test, public activation, or broad typed-task compatibility is proven. Re-run the retained continuation fixtures against the eventual cutover, and still cover full cross-path cancellation and migration before a default enable decision.
