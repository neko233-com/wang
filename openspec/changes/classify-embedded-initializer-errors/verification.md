# Verification plan

Status: source only. Run locally on the isolated Windows candidate, not against a previous DLL.

```pwsh
cargo test --locked --offline -j 2 -p wang-embed --test initializer_status -- --nocapture --test-threads=1
openspec validate classify-embedded-initializer-errors --strict
openspec validate embed-value-handles --type spec --strict
```

Use owned process jobs with a finite deadline, both output streams captured to EOF, and zero remaining members. Preserve the first failing evidence. No unrelated test targets are needed.

For each checked engine:

1. Start a previously working program and retain a result token. Supply the same replacement from source or an ABI2 server archive. The registered configuration callback declines normally with status 2; the outer API and its sole diagnostic must both report 4, preserve the failing source and cause, and leave the source result untouched.
2. Confirm the old program continues from its advanced counter and the held value is readable and releasable. The callback visit remains observable.
3. Accept that same candidate. Require the successful application to handle Result.Err(0) without a second diagnostic, release its local Rc clone on early return and expose only an ordinary scalar.

Static review: source-check and archive-decode refusals stay at 3; VM preflight must not reach evaluation. Do not run malformed inputs, trigger traps or assert global unwind safety. This is a Rust integration consumer of checked C entry points, not a standalone DLL, CLI, PE or other-platform verification.
