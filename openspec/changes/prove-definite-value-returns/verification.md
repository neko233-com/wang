# Definite value returns: Windows x64 verification

The [positive source](../../../tests/definite-value-returns.test.wang) reaches
a value in the first iteration. It checks the two field values on each of
two class construction paths, both presence of zero and absence, and an inner
break that leaves only its own loop. The skipped right operand of
`true || probe()` must leave the counter at zero.

## Checker and VM

The single focused [Cargo invocation](tasks.md) on
`c17cda0e5e77c1affb69703737918c9cbdc70148` (tree
`33a0af27e9d0458186a8c3307cd2e84322534511`) added
`--message-format=json-render-diagnostics` to identify the three actual test
images and dependency files. **17 passed**, none failed, ignored or filtered.

| Target | Passed | Executable SHA-256 | Dependency file SHA-256 |
|---|---:|---|---|
| `definite_value_returns` | 5 | `D18CB6DE8E087632B790BBF19BC140367DECD5A59AAE3C469B5FD8C13361D7D9` | `60102DF57A341E61D7C26A2F20295F564E2D2885292F751C13A7B52C645B2C22` |
| `f2_definite_initialization` | 5 | `24C59A82D6B1F5AD5B3210B3A4556EFD3F57D4F3FDCBD1A20FB17BA73A2C021F` | `8F3F5360CDD0B509BEC00413EA1454785000D5DE2C5E411BA3B54C728212BB3A` |
| `f2_void_value_slots` | 7 | `2C4251D74CEF31589173F4BA7B45461E1D82AA023A9923BF28E2529FD28D089F` | `D13674E8E02913E674566DDC52E5486509276E5945072A921C40D5F4727AD58A` |

The five new tests include the VM output assertion and seven additional
accepted bodies. All 20 negative examples are **check only**: 13 missing or
unproved returns at the signature, four field, type, empty-return or
exhaustiveness errors in skipped code, and three unchanged restrictions on
methods, async functions and generic specializations. No incomplete or
potentially divergent control was executed.

## Nine consumer jobs

Combined revision `3008db7e25acab94f192fcfd983ea64743c317ae`, tree
`6676b375ba270cb15ec6345311530368e96cc1d2`, contains the core
revision. Ten change paths matched exactly. The combined checker and language
reference differed from the core revision only in unrelated reflection
sections. These jobs used the same frozen default CLI, with the four embedded
runtime objects verified byte for byte. They did not rebuild the CLI or repeat
the 17 tests.

1. `wang test definite-value-returns.test.wang --strict -j 1`: 1 passed,
   none skipped or failed.
2. `wang format definite-value-returns.test.wang --check`: 1 checked, 0 formatted.
3. `wang run main.wang`: byte-identical copy of the positive source.
4. `wang build-lib main.wang -o program.wanglib`: `wanglib/1`, ABI 2,
   one entry module with the original source, no required modules or links.
5. `wang build main.wang --no-plugins -o native`: self-linked `bin-aot`
   COFF/PE for `x86_64-pc-windows-msvc`.
6. `wang run program.wanglib`: only the archive in a clean directory,
   external source retired, fresh home. Stderr contained only
   `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)`.
7. Standalone `main.exe` copied alone into a separate empty directory.
8. `openspec validate prove-definite-value-returns --strict`: valid.
9. `openspec validate type-system-generics --type spec --strict`: valid.

Jobs 3, 6 and 7 each produced exactly `7\n9\n0\n-1\n4\n3\n0\n` (15 bytes, LF).
Source VM and PE stderr were empty. The Cargo group and all nine consumers
ran in bounded Jobs enrolled before execution. All returned 0 with both
streams at EOF and zero active members without forced cleanup.

| Evidence | SHA-256 |
|---|---|
| Healthy Wang source | `CA45DCE5B195A8E5BB19152BD8DACCA19CC0AA05F12181A89B6C5743046E3332` |
| Frozen CLI | `53F29A37181ED9C9230629B0EE6D13D5435330BA4CB5F2A44081963FCF5AF69D` |
| Aggregate CLI dependency file | `27613F1568F22F0CB25BD472891994B7078A1759590F401E67AC8497FA77FAAA` |
| Shared build artifact map | `52438666995891726C65227CE7E20B325A16D28E9A73C302E21213B14FC123DF` |
| Archive | `C83116502016C849D666296A9790B1981C93F94A20E101996B7E5B26A25DAB64` |
| Native pack manifest | `8126E16CB2527D570D4710158DA916DDB28C61D42BFF0C6199BAD32D21694DDF` |
| Standalone PE | `9E419013A17D291016EABA1BFF28D3FDE5BC2A9D1900761797CDFB84212A0E76` |
| Each program stdout | `AC1325CD3B60FE8215DA4E45417FBEA7F1DDF81287504A4C4ACB4F970161D711` |
| Core index (25 files) | `9F6ECEC91A58567092AD9EEA464D4FB223B87A5B719C5A5022C88174044E78F4` |
| Consumer index (61 files) | `B863EF5BBF6C01975AEF35DC93BF9AC80F9AFE5B48CA5AA95FC1750FD36DC344` |

These are observable results under normal VM dispatch and native lowering,
not a claim of register execution, general termination analysis or complete
nullability coverage.
