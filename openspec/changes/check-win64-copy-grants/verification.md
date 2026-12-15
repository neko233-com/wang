# Windows x64 copy grants: measured result

Measured `906cdc6f60cdcda631e9d05f338cede8fb0463dd` (tree `f0150b08ec30df725702dc3097c48ff7f84a3ccb`). All eleven files from `475e9449f827aa90543a36fe474d9e6e5412b352` matched byte-for-byte in Git. The [original gate](validation.md) is unchanged (SHA-256 `671F5A0F5590E01FF18B85BDAF975EEE2789FB95BD5BFC4B5B91EA834FBCD524`). Digests below are SHA-256 of the actual files.

## Two distinct checks

**Policy: 7/7, in memory only.** The [isolated C control](../../../crates/wang-aot/tests/fixtures/windows_copy_guard.c) used the two unchanged definitions of `t_sys_need` and `t_sys_copy_guard` from the measured [runtime](../../../crates/wang-aot/src/runtime_types.c), with fixed flags and an error recorder. Both grants allowed the operation without an error. Missing read identified the source, missing write identified the destination, and missing both identified the source first. Each refusal reported the existing permission kind and message exactly once. Repeating those three classifications with a zero recorder return still denied each one. No file dispatcher was linked into the control. It did not exercise denial against a real file or induce an allocation failure.

**Authorized consumer: 8/8 Jobs.** The [Wang fixture](../../../tests/fixtures/fs-copy-grants.wang) ran only with default grants, in three independent empty scratch directories populated by the host. Source VM (59272), archive build (127092), default self-link without plugins (96700), isolated ABI 2 VM (63444), direct AMD64 PE (68752), fixture format check (24600), strict change (53020) and strict `stdlib-fs` (43716) passed. The source copy was moved aside before cold execution. Its separate archive directory held only the package, with a fresh Wang home. The archive had exactly the original entry and the built-in `fs` module, both byte-checked. All three executions wrote `copy ok` plus LF (8 bytes); only the cold VM reported the normal two-module install notice (63 bytes) on stderr.

Host enumeration and direct byte comparisons found exactly these three ordinary files in each working directory before and after:

| Name | Initial hex | Final hex |
|---|---|---|
| `sprite-source.bin` | `00ff410062` | `00ff410062` |
| `sprite-cache.bin` | `6f6c64` | `00ff410062` |
| `sprite-keep.bin` | `6b657074` | `6b657074` |

## Artifact chain

The combined candidate used **one** Types rebuild from the six current raw files, including the updated bytes implementation. The AMD64 object had a single defined external marker `wang_types_input_v1_859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7`. The new Sync object was paired from its frozen build only after checking the source digest. The tracked FS and unchanged Log objects were retained. The shared default CLI contained all four complete objects and the exact `fs.wang` bytes at offset 27512821. The consumer gate did not rebuild the CLI.

| Artifact | Digest |
|---|---|
| Runtime C / six-input receipt | `BA3963E5DD1851BE43624DB217673BC94CDFE3449A896EBFB421DC0A09B607EA` / `C77821359004C1BFFB0AAE6749223007DED9167737134C3CCB2EF91A10A548D6` |
| Types COFF, 377,638 bytes | `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E` |
| Sync source / COFF | `698E5EA16838A4C74A9E56E9C7BAEF3423D435719C82DC0385CE019D7F0DB037` / `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942` |
| FS / Log COFF | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` / `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` |
| CLI / package dependency record | `365717840C505839C9400890BC0B8A3A6C4237E78C51038B99846BB4008476EA` / `5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1` |
| Shared CLI build receipt | `8F6BCDDF05404442C95A28C6B454255FE274EB8B776936673B885F23B7A549D6` |
| C control (CRLF) / extracted functions | `15E973B9E2AB4E1A32B82242CD90E7ED88FCB6EA951B9C3C2F799B7B90EC256E` / `1E0AAA54CDE7C9038065A84E1F079B0E021B68D93A0A76FC1928A209D11C860E` |
| Pure control image | `6EECA1F29EA5833D4827BE83D4AC0B3A9466878F22D06AFF4A1C65F52AA8C8D6` |
| Wang entry / fs module | `A3B56842AB36DC7EC2D9343C230A6142B8D499F4A58E12BF90C6AD528B7DDAB4` / `680AE0B7767817AEAF4CC15290676261FACB7C977B6789AE5B1B040A4ABDB8F2` |
| ABI 2 archive and cold copy, 12,943 bytes | `955C4EB94F8FE4327A70B13E65A2C91454A85DBEAF29E9C40AFA39F1497F2A65` |
| Native image, 52,736 bytes / pack manifest | `B1F63E3DB1D7BBC3039CB5AD72CD246978773DE54AB499EEE2734E53C82B262B` / `C1B995DF6700279AD9AA104C483454B6A3E8E13B1D7E3FC0B1D9AE203A05B83D` |
| Matched stdout / cold install notice | `E8C87D518395B1959AD1D1611B867F1B887B6E63A4EA883C5A4A0444BCF532C4` / `7973F9EC239AFF8F11EFB2751157856667BC51A40DAD2DCAC3037BD897CACF70` |
| Three matching host inventories, before / after | `1FABC58289E9B0F4138799264EAC6CECCB2E5F6AF4320EFE76E63D91CCA175B5` / `38A8959BEFE15DA4F5083F8D805AB06DE49DF8A106C9E56DD5F4A232D049EAC7` |

## Supervision and limits

All focused Jobs were enrolled before execution. The Types compiler driver (85028) and control compiler driver (41016) each exited 0 with both streams at EOF, but **did not drain naturally**: each retained one owned compiler helper (`vctip` 43100 and 126028 respectively). Each dedicated Job was stopped and verified empty. The control image (70884) returned 0 with empty streams and drained naturally. The shared CLI build (30836) and all eight consumer Jobs returned 0 and reached zero active members without forced cleanup. Each consumer receipt recorded both EOFs. The earlier OpenSpec scaffold status command (65516) exited 0 but its immediate activity check was nonzero; its own Job was cleaned up. It was not a strict validation or a product gate.

| Local receipt index | Digest |
|---|---|
| Types | `98713882C52DF7FC5AA7D9DA44106F63784B3F3C5ADF0A389777CA18E07A4D5F` |
| Policy | `DDB66E9420FEB3A7CF08FFA3D04C73C01FC6B0D75F54335B2C8D19E20BAEDFAA` |
| Asset pairing | `5F8BE57023830824DF1CA829611CCBD3AF485BC74FCB86ECD1C4C50CE1C4B3EB` |
| Consumer, 77 entries | `F287A86C2B4BD1FB62CE613DD7F7090332FB339A3C8D16AD8AFBEBF64C7C4236` |

This result covers the sequential copy decision and ordinary authorized copies only. It does not establish concurrent revocation, host error or OOM behavior, real denied I/O, link handling, other backends, compile-time access policy or the full capabilities contract.
