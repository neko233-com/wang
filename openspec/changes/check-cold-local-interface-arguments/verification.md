# Windows verification: one proved local interface argument

Measured source: `c45c45e0b3a0b7b11686f27f7040bda18b0c62a0`;
tree `d24c116eab4052c443bac5860a541ebf8764569f`; parent
`dea587fecdd677c19642cf798c12f5a774c3f511`.

One actual Windows x64 command ran:

```text
cargo test --locked --offline -j2 -p wang-core --test cold_local_interface_arguments -- --test-threads=1
```

**5 passed, 0 failed, 0 ignored, 0 measured, 0 filtered.** The checker
accepted fully ready alternatives and an unrelated unused implementation;
both truly reaching premature alternatives produced exactly
`E_GLOBAL_INIT_ORDER` at `inspect(ready.Len() > 0)`, with the reader
`Late.sample` and the `later` declaration notes. Empty-loop and early-return
edges did not affect a later call. The same-name control rejected when the
inner declaration was used, but accepted the outer binding on scope exit
and in the shadowing initializer's RHS. The open-assignment and formal
forwarding cases retained their existing acceptance for the supplied benign
sources. These results only verify checker acceptance and diagnostics; none
of the Wang programs were loaded into a VM or compiled as native consumers.

Guarded Cargo PID **53596** was the only member at before-execution
enrollment and had no competing Cargo root. It returned **0** within its
180-second limit. Both streams reached EOF and the Job reached natural
Active=0 with no forced stop (recorded 59,625 ms; test harness 0.01 s).
No old cases, CLI, VM, host or native Wang consumers ran.

## Raw evidence

Local receipt bank: `w72-cold-local-arguments-preenrolled-c45c45e0`.
All digests are SHA-256.

| Artifact | SHA-256 |
|---|---|
| Guard script `gate-v2.ps1` | `A82463FE859E8F62C495F7ABBB81CE94EFB29CE74B8E3F00DDE632D4CA75E750` |
| Receipt index | `6920D0F3C26295F082488981C0897EB8F2E404179E5A395F3FF878091D9B2B85` |
| Root result and Job status | `ACB9DB7FAB00441A59A6EBF384E426FE29787568F7D9B01A5013DC6584C71486` |
| Exact command record | `7F60E09D0E0DB904EAE38D25743ED27C7CCCEE93F332BD6F32A2C982D9BBEF31` |
| Raw stdout | `74466C1DECEA6EF6BE33AFD59A4A5A31C8A43C4B9551C0A38125E8350C046D0B` |
| Raw stderr | `ED4EF481A3463C83237A607A0D1E94DD4EA6D84AAED0DECF5B09D3A404DA040D` |
| Real `cold_local_interface_arguments-88111ca4946732ea.exe` | `FD952A48D47419D100214B4BFCC9A42ECE09A30F5C412FAFF25807DD5F22551D` |
| Matching integration `.d` | `B6FF00FEDEEA889AC7CFF592C908C83FA2A7D3C6651AE6A9D11996CF4C4DC1DD` |

The prior guard's outer exit 1 was a **zero-Job preflight**: its final
Cargo guard referenced an unset old hash variable even though the real Cargo
hash matched its pin. That receipt remains unchanged at index
`8D3CF2660581D967F3BF7058BE1FB85005EA485A12B3C85801CC2CF7D5ECD555`.
The first actual run corrected only that guard variable and used an absent
receipt directory. Source, Cargo, command, and test scope did not change.

This evidence does not establish general definite assignment or opaque cold
initialization soundness, runtime or archive behavior, or additional
calling forms. No existing proof gate was replayed.

## W72 integrated verification

The dedicated OpenSpec change passed independently on `19d62801`
(receipt index SHA-256 `59D2DEC5903B55EFAA63BC7B8FA564AEC168F2682DDE187CF3910C0A6E002F1F`).
The amended language-core canonical spec passed on `1eef49de` (tree
`12f51aa1bc4a05f57a88b697e2bd448c19641259`; exact Job
`20DBC6EE65A2B7DFC5D07DBA64777CF9E564E53493AB8FBF2E34E40293097E1F`).
These are spec checks. The earlier five checker-only tests are the
language evidence; no negative or unproved program was executed.
