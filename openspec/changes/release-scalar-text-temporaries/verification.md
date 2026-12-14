## Focused Windows x64 verification

With the same current official runtime objects used for the default CLI, both experimental opt-ins and `WANG_AOT_CC` unset, run this one target inside a bounded local Windows Job:

```powershell
cargo test --locked --offline -j 2 -p wang-cli --test scalar_text_reads -- --nocapture
```

The test builds one ordinary AMD64 PE from the checked-in fixture and checks its pack target and PE runtime retention. It runs the source and that same image at 1024 and 2048 iterations. Every process uses the existing pre-entry Windows Job supervisor, a private directory, explicit handles and a 20-second limit. A timeout, surviving descendant, missing status or nonzero exit fails the test.

The expected checksum per round is the sum of sixteen distinct powers of two, 65535. This includes the hot path `state == "idle" || event.StartsWith("move:")`. Each result line is followed by a zero poll count (the skipped right-hand side must stay skipped) and five unchanged `猫abc` lines (original, alias, field, identity function result and text recovered from bytes). The loop's text inputs remain under 256 bytes. Only the PE receives `WANG_AOT_MEMSTATS=1`: `alloc_n` must rise, `free_n` must be positive and `alloc_n - free_n` must remain equal without underflow, i.e. the allocation and free event deltas are equal and positive. This compares two logical event balances, not a bound on RSS or the arena high-water mark.

No previous binary or unverified mixed runtime is part of the test.
