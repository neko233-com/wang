# Windows checked Option match verification

NEKO233 x64 Windows MSVC, exact parent `cd865dd31e070c90cd1173fb2f09c3c0175c5bac`, offline Rust builds. Old CLI SHA-256 `D6F8E446041B30F1F68CA95FE54E523F6F02D2D8F8FA00D31FAADD0C3B0B930C`; final CLI `C785DF27572254C5E4B08DC0E7DAE95C9EBD027BE0248CA30F2791C62BC84CC3`.

## Ordinary checker comparison

Paired actual `wang check <fixture> --json` on 12 small enum-match cases. None-first previously emitted two `E_OPTION_CONTEXT` diagnostics (on Some and the eventual return of the bool local); Some-first had one on None. Both now check with no diagnostic, as does a typed sibling function independently returning `Option<int32>`. The other nine cases have identical acceptance, exit and diagnostic code/message/file basename/line/column/byte span: explicit local and direct return context, all-None bool and failed back-propagation to int32, typed conflicts with or without annotation, shadowed namespace, malformed None and guard. `Option.None(1)` still gives `E_OPTION_CONSTRUCTOR` at 7:24, bytes [280,294); the integer guard still gives the primary bool type mismatch at 7:25, bytes [281,282), with existing secondary diagnostics unchanged.

## Checked plan and executions

- `cargo test --locked --offline -p wang-core --test executable_match_plan -- --nocapture`: 5 passed. Both arm orders' plans keep guard positions, and checked types and constructor resolutions agree on both the packed int32 and split int64 carriers. Tests reject an incompatible width, concrete bool payload, saved bool Option, an aliased ordinary call returning Option, invalid guard and invalid empty arity; standalone and all-None bool stay accepted.
- Formatted fixture `tests/l02-option-match-inference.test.wang` SHA-256 `D2852E0AA41118E56DBA371441BED935AA4F5AAD68202E387C7748D799EFF88B`. Run `wang run <source>`, `wang build-lib <source> -o <archive>` then `wang run <archive>`, and `wang build-bin <source> -o <out>` then run the default self-linked Win64 PE (no plugin requested). All three print `contextual Option match passed` with exit 0. The fixture asserts exact guard/subject/payload call traces, typed sibling calls, absence versus present zero, and the signed int64 minimum.
- Archive SHA-256 `E07B60851CBF37AD7904B1B54EB68D692CA3BD244D64071BFA5D1393830A537F`; default PE SHA-256 `510C4494EAFF85E29E34F37F779C86B6AAF33642335424D5EAD5A0D5A98AF65A` (receipt `target=bin-aot`, self-linked runtime). Scoped formatting, OpenSpec change/canonical spec and diff validation passed.

Only checker reconciliation of already-resolved empty scalar constructors changed. No wire, ABI, general inference, named payload enums, plugin or cross-platform claims.
