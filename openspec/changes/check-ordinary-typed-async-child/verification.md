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
