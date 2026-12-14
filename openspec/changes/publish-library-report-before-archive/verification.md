## W19 failure control on Foshan, Windows

CLI SHA-256 `0F1F56E101566FD263C2B5E1F7A33CB27E982AB34DE3BB9FC9277F9D80DE08EE` (code 9e0b0f7; c110306 adds records). In an isolated temporary project, package A and then changed package B targeted the same `proof.wanglib`. A read-only Windows handle shared only for reading held `proof.pack.json` during B. Both children exited and were waited within their individual 12 second deadlines.

| Step | Exit | Archive SHA-256 | Report SHA-256 |
| --- | ---: | --- | --- |
| A, PID 67428 | 0 | 5B372F129CA3DDBB9EA869A3C388AEB7E3E70081E03A10B4553D88BB58C496FF | 6AB57B8FA9D105412A67DEAF233B6ED297F964DC7AA7D93FB3DE95C63E8824B6 |
| B, PID 26124 | 1 | 932B7091E54F60E86DA345CF9A88F7351069D79B1B2B0CED7FF9018A93667FF7 | 6AB57B8FA9D105412A67DEAF233B6ED297F964DC7AA7D93FB3DE95C63E8824B6 |

B printed `wanglib: wrote` and then failed with OS error 32 writing the report. This is the old failure control, not a passing receipt. Neither archive was run and no watcher was started.

## Candidate acceptance

Use the local offline Windows toolchain with the typed experiment disabled. Suggested filters: `cargo test --locked --offline -j2 -p wang-core --lib library_pair_` and `cargo test --locked --offline -j2 -p wang-cli --bin wang library_pair_`. Run under the local deadline and process ownership wrapper. The paired CLI observation must preserve A on the blocked attempt and publish B only on the successful retry.

Combined Windows CLI 0b5400983864094084c7a56e0693df7496246112, SHA-256 F4E9ECA192453293928D452EA3BC9FB5516DC79FCB1B344FA4019BEDCFA37C19: core 2/2, CLI 3/3. Both real commands succeeded, then failed safely with original archive and report byte-identical under a Windows reader lock, and succeeded on retry with both bytes updated, no staging residue and no success message on failure. No archived program or watcher was run for this check.
