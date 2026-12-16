# W200: Ordinary VM cancellation-token ownership

Ordinary VM cancellation tokens now own their shared cancellation flag. A Wang alias, queued transfer and active task cancellation state each retain that flag only while needed. The token's display and cancellation behavior are unchanged; Task and Channel registries are unchanged.

## Scoped Windows x64 verification

Two original artifacts from the same local offline compile were run once each on Foshan, one supervised process at a time. The measured source was d0990ce3b3f5c9d4334e5e654422fa0cd2625370 (tree ab9a29887a129ae87bd0ef6eab3067a7b8f35d65).

| Exact test | Verified behavior | Terminal receipt SHA-256 |
|---|---|---|
| `builtins::cancellation_token_tests::ordinary_token_lives_only_in_vm_values_transfers_and_active_consumers` | Real checked token aliases, Any cast and reflection preserve identity. A weak witness survives the queued transfer and then the active cancellation state, and expires after the last owner releases it. An integer-only token object cannot substitute for the real token. No worker is started. | `E27382FCD7A075FC570C1740C7B6F5EC852180ED281A2325CF5C4B5F2B20A543` |
| `embed_resource_guard_checks_callback_inputs_and_return_before_dispatch` | A genuine token erased to Any cannot cross the in-process Embed callback boundary. A callback declared to return a token is also refused. Neither callback runs and neither refusal publishes a result. No application DLL is loaded. | `699E36C41C71AE9B48949EFB58BA071B452F327A0C795512611A07AFCE450197` |

The original compile postflight refused a stale Embed import library. That refusal is retained. A read-only requalification accepted only the two original test images and their measured dependency evidence; the stale import library, Embed DLL, and Embed libtest were excluded. The compile was not replayed. The requalification receipt SHA-256 is `9094AFDF98BD68BBE99E0C72488E7B25870515BEA1A29D3DCB62A2CF47E2CADD`.

Each test exited naturally with code 0, reported one exact passing test, produced no stderr, and was reaped after both raw streams reached EOF. Both jobs had zero remaining processes. Both verified empty working directories were removed; the bounded raw captures and terminal receipts were retained.

This does not test native workers, nested token extraction, a separate external DLL or cross-platform behavior. No full regression or formal platform gate ran. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
