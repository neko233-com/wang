# Windows verification: deterministic signed integer records

The [focused checks](validation.md) ran on Foshan in two stages. The static
compiler tests ran on `96e3702b0f097905c2ce032742b79dbf9d753a13`
(tree `1d0835d411e4a38c8b9b2ef07fff6d639022566a`). The healthy Wang
consumers used the shared default CLI built on
`28e028bfd2408e831dce4b630e5503521ce0c334`
(tree `d91ad57751804851c21ee6fda0a7a22ec5ab249c`). All 15 paths other
than the shared language reference matched the original source commit.
The integrated reference retained this change's exact sentence.

## Static checker

The four selected [effect tests](../../../crates/wang-core/tests/effect_contracts.rs)
passed, with 14 filtered out. An imported record with the same display name as
a local class was accepted by its checked key. The 25 negative controls
checked 24 effect refusals and the ordinary read-only field diagnostic.
They covered hidden operations in initializers and cast operands, a producer
that writes output, a global, class and nested values, a record parameter,
other widths and unaffected effect contracts. No rejected Wang program ran.

Cargo exited 0 with both streams drained and no active Job members. The
original supervisor subsequently exited 1 while indexing a nonexistent
`debug/deps` directory. The actual test executable was identified from
Cargo's recorded `Running` line under `debug/build/wang-core/69d139d19e7aa375/out`.
Its dependency file named the expected test; the separate core dependency file
named the effect checker and MINSTD. The original executable, dependency files
and raw logs were preserved without rebuilding or rerunning the tests.

## Healthy consumers

- The shared compiler contained the exact Wang module and all four checked
  runtime objects. The [MINSTD file](../../../crates/wang-core/stdlib/tests/minstd.test.wang)
  passed 10/10 in strict VM (none skipped) and 10/10 in strict native
  (none unsupported). The existing [spawn example](../../../examples/replay_spawns.wang)
  printed 641, 1003 and 221 as three LF lines in the VM.
- The [new consumer](../../../tests/fixtures/deterministic-integer-draw.wang)
  printed seven complete triples, 21 LF lines totaling 120 bytes. Source
  VM, cold ABI2 and directly executed Win64 PE each matched the independent
  arbitrary-precision reference byte for byte. With budget 2 the checkpoint
  remained 2147483646 and the result was (−2, 0) for index and consumption.
  Retrying with budget 3 and replaying directly both returned
  (856088761, 856088760, 3). The next step returned (232763010, 232763009, 1).
  Singleton, full-range and 12-way draws matched as well.
- The ABI2 archive contained the exact entry and MINSTD source and one import
  link. The staged source was moved aside before the cold run, which used
  a fresh home and a separate directory with only the archive. The only
  diagnostic was the two-module installation notice. The plugin-free
  `bin-aot` build reported a PE runtime and produced a standalone AMD64
  PE32+ image. Source VM and direct PE produced no stderr.
- Formatting checked the two changed Wang files without writing. Strict
  validation passed for `prove-deterministic-integer-records`,
  `effect-contracts` and `stdlib-minstd`. All 12 consumer Jobs were
  enrolled before execution and exited 0 with both streams drained and
  zero active members naturally. No retries or forced stops.

This proves a scoped signed-integer result path, not aggregate parameters,
lossless narrowing, allocation or panic freedom, scheduler independence,
whole-program determinism or non-Windows support.

## SHA-256 evidence

| Item | Digest |
| --- | --- |
| Static test executable | `80B9E01744707251964316A718547EAC63B6FC40CE73C355944753BB52495A00` |
| Test dependency file | `38A931D868F84E7EE26C719D01A11E2A84FB4AD633BFC4C02EE5A092039B5468` |
| Core dependency file | `0536403ECE3376AD612E55F544D92F7B78E1A52E36F2C3D8AA0148A255643C51` |
| Static test stdout | `59CB0B78FA70B3EEB4E7500AE2219EE8FFB8DB60D46F6CF864E80BB8B18959CD` |
| Static receipt index (12 files) | `97DA275864A5CFE2E6073FBD2F38E82AC269F6EF2E6126DD1137DC3EB29B1EB1` |
| Shared compiler | `C8088DE3BB6100E8D818EEFAE50C111E127432BDDF0A281352ED35604108EA47` |
| Aggregate dependency file | `0C8A38EB6AAC940CE9F1830BB48A249E6744F59FA7CB9921EE0FF3DB5523E112` |
| Producer artifact list | `42160AC844EF95BC1D513076F0999D606624C1EDE43080F50E2F9B217617328E` |
| Embedded MINSTD (2,330 bytes at offset 27,484,750) | `F3DF2B4056B93895495C1109A51CD03B8100C2167B5924B6DA9BAB8614F7398B` |
| Healthy fixture | `0086AA827DBFDED0062E5EF69E8BFDE342A0455BC06956F433B39BDD34011618` |
| Reference and each of the three outputs | `6C94C72C8500D04618C08F78FD9F0B1FE96888B36333934FF9D87FB8F2DEA21D` |
| Two-module ABI2 archive (3,613 bytes) | `B280FE6381DC3D1AA3E555ECD293A5A2CC6E7720863A648AEBE259CE8BCBE7B9` |
| AMD64 PE (9,216 bytes) | `67581172BA3FBBB3FF91412DCB9FC4447A80B526B76C7C15F52F9BB2AD687814` |
| Native pack report | `FE6482E72160B8764569F5E85215BA776AE25B9FBB49E0638376FAD13FC5C577` |
| Existing spawn example output | `549A0E9B44832683626FCEB2960BA2AA91C2DA56342634A78D084F271C55B4CB` |
| Raw-stream Job helper | `F3F080339F96B379333F54314C2332E142090B4C9523EDAE0B1B0445F56D8C3F` |
| Static runner | `A4BEB6E1059D34A84B8AEE3D5BD612A2AD5A4F8F78A3A8CB647BA897ABA2C6CC` |
| Consumer runner | `DBE357732CF5291D250A30958A095790C249C4E81DCF3D5F894716E2F7218995` |
| Consumer receipt index (93 files) | `5E64374BC8557E88B9B6C70670ED35966212594A6A54731F4DBED2F2B6D0EFF3` |
