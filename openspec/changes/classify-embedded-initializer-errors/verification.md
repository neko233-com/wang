# Verification plan

Original plan (results below). Run locally on the isolated Windows candidate, not against a previous DLL.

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

## Windows x64 MSVC result

The plan above was exercised on `7eff803dba7b0856089a547892429e88d85a7be8` (tree `dc01a3fb14e9e74d837adf7a9299a50395652337`).

- **2/2 passed**, none filtered or ignored: `source_initializer_reports_runtime_and_preserves_prior_state` and `archive_initializer_reports_runtime_and_preserves_prior_state`. Each used a separate checked v1 engine. The second loaded the same candidate from a freshly encoded in-memory server archive (ABI2).
- The host's normal refusal (2) yielded status 4 plus exactly one matching diagnostic naming the candidate global, the source and the callback cause. The source output remained 71. Both engines retained the previous result handle, advanced the old counter from 42 to 43, and read 42 through the retained handle before releasing it.
- On the next load the same callback accepted. The handled `Result.Err(0)` returned scalar 17 without another report. The post-try suffix stayed skipped and the weak observer saw the same Rc strong count across the call. Both callback visits remained visible.
- Both scoped strict checks above reported valid with empty stderr. Cargo and the two validators entered separate bounded Windows jobs before execution, exited 0, reached EOF on both streams and drained naturally to zero. Cargo emitted three core warnings.

SHA-256: integration binary `0A329D18F1EC6FFFC3FF4722EC48126CA3EC4F40422753621845D3F26EAAED6F`; build receipt `257E8E0BCE67246FBDA460221FB23BC0700503C65CAD94DCA409A36F009E2A5A`; strict receipt `F422708C9C076A224386CBB69F66723826A8720C82ECE5471F892ABADBCE232A`.

The build receipt also identifies the shared CLI; neither embedding case used it. Preflight status 3 was reviewed in source, not exercised here. These cases do not establish general panic containment, rollback of host effects, independent DLL or standalone program behavior, or completion of the full errors contract.
