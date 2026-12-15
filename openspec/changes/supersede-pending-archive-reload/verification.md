# Scoped Win64 verification

Measured source: `d997394f1ad443f5693cf0a7a3caef0a7a167f3c`.
Measured tree: `9927878416ea56252b5bdb4e51394fba84a19cf4`.

One locked, offline Windows MSVC invocation:

```text
cargo test --locked --offline -j2 -p wang-cli --test watch_archive -- --exact --test-threads=1 archive_watch_only_complete_refusals_withdraw_archive_offers archive_watch_rejected_new_image_withdraws_only_pending_program
```

- **2 passed; 4 filtered.** The in-process observer exercises unavailable inputs, a duplicate read diagnostic, exact-byte restoration, and an EOF-truncated envelope without removing B. A fully parsed ABI2 image refused by its baked capability policy does remove B and is deduplicated afterward. A later valid offer queues, and the archive refusal leaves a pending source offer alone.
- The live Win64 watcher, PID **98752**, held A in a finite nested call, observed B's actual queue acknowledgement, then reported C's capability refusal. Releasing A produced `A-resumed:11` and entered its second hold, without executing B or C. A new actual queue acknowledgement preceded release and `D:11` with the sole installation notice in that same process. The fixture requires successful natural exit and no extra application output. C was not executed.
- PID **115856** was admitted to its 180-second Job before execution. It exited naturally with code 0, both streams at EOF and no active processes after 110.872 seconds. The watcher separately recorded code 0, both streams at EOF, zero active processes and no issues. No forced stop was used. Both compile slot censuses had zero other roots.

| Receipt | SHA-256 |
| --- | --- |
| Runner | `079B91621338FE66CF301D4F6A23555912D1F8B791D9D118A797B11A2BE3CC3F` |
| Source, toolchain and inputs manifest | `663EEF9D6D3A804089968544C8DE3BA4FB5ADC3B0187C21B65714B4CCA175B9D` |
| Outer Job | `C506CA36EABD0AABA982C7CD1609F53823CF4B7087C0F3528CEA9E2CE07D31DF` |
| Raw stdout | `CE17FEFD8CD26AFA833ECEA6A004A6EA8522BD15A4FD9E5ED64791B0222792E2` |
| Raw stderr, including watcher exit receipt | `240D803E59D634FBB2AB4EFB227DF2454C5208C593D482A18FADF8B1839EB513` |
| Artifact index | `5D869F4418F025A7834E0A1291DA943D408DF9D82E26D8F2789737F1DAFFF680` |
| Actual integration test PE and dep-info | `78CDDAC2E2340FE0C66788CBA855326C6479F6976E562122E5B77484250D923A` / `05348A694060B49915D2E1B9BDBC1D8A464981F8B7B2740BA50E72AB6C60C743` |
| Actual CLI PE, selected by the test dep-info | `1AA0CA862C8AEF71FE50C86F1C5617B7941AB3F645DFD46BC070315DFF536FA1` |

This proves the specified CLI observer and mailbox transition on Windows. It does not revoke an offer the VM already took, attest a producer transaction or archive authenticity, prove a separate internal watcher thread join, or cover native-plugin adapters, C ABI or other platforms. No OpenSpec command, full regression suite, old archive scenario or extra CLI build was run in this gate.

## W74 integrated verification

The dedicated strict check passed on the exact docs-only
`68b63266` with genuine Node Job SHA-256
`95CB3ECB07C2AD27A3ED00AFD8392EEA5E363BE33C9CA47464C7560475C250CA`.
The integrated canonical hot-reload spec was validated independently;
it does not replace the two earlier focused tests. Those are the
evidence for positively observed complete refusals and the actual
bounded same-process Windows watcher. No package, watcher, runtime
integration rerun, arbitrary incomplete or missing input cancellation,
or host ABI change is claimed by this spec check.
