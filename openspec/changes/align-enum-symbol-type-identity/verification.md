# Windows symbol query verification

Base `3fec236517630b87cdb56fbb6095c6b323edfa6a`, Foshan, 2026-12-15 local.

## Before

The verified baseline CLI returned exit 0 and `ok: true` for `wang symbols main.wang --json` on:

```wang
enum Motion { Idle(), Move(int32) }
fn pass(s: Motion) -> Motion { return s; }
fn main() {}
```

The declaration reported `enum:10:m0::Motion` while `pass` reported `fn(payload-enum:10:m0::Motion)->payload-enum:10:m0::Motion`. The bounded query exited and its temporary project was removed.

## After

```powershell
$env:WANG_P01_TYPED_ASYNC = $null
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline -j 2 -p wang-cli --bin wang -- inspect::enum_symbol_tests:: --test-threads=1 --nocapture
openspec validate align-enum-symbol-type-identity --strict
```

The Cargo compilation and filtered CLI harness were performed separately under 180 s and 25 s deadlines. Both exited normally; 3 passed, 0 failed, 13 filtered out.

- The declaration now reports `payload-enum:10:m0::Motion`, matching both positions in the signature. Its declaration symbol remains `enum:m0::Motion`.
- An entry integral enum and two imported payload enums with the same display name retain separate module-qualified keys, including unused declarations.
- An unsupported int64 payload still produces E_PAYLOAD_ENUM_DECL with its source file and span.

The focused tests use the real checker and CLI JSON projection in-process. They do not execute Wang code, publish an archive, link an AOT product or check another platform. Prebuilt Win64 runtime objects missing from the detached checkout do not participate in these queries. Only this OpenSpec change and the staged diff were validated.
