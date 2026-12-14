## Scope

On the isolated Windows source tree run `pwsh -NoProfile -File ./openspec/changes/check-unit-capture-closure/verify-sources.ps1`. This compares four controls against their migrated sources. It normalizes the old launcher spelling and Join/Await prefixes versus explicit nominal matching; all other code and assertions must agree after newline normalization.

The source audit found 13 direct invocation sites and seven one-site workers across four pairs. This is not a runtime count or acceptance result. The focused checker target is `cargo test -j 2 -p wang-core --test checked_unit_await --test checked_async_child`. Runtime checks belong to the coordinated local group. Do not run the gated worker fixture directly: it waits for two external signals and needs a bounded harness with owned-process cleanup.
