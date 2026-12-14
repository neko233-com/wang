## Design

Keep existing signed token, AST, literal type and default inference for small integers. A source magnitude above int64::MAX has a distinct lexer/AST leaf so it cannot be mistaken for negative signed bits. Check the leaf only under uint64 context (for example ascribed assignment, typed call/return, an explicit cast, or a compatible checked operand). Never infer a new default type for a bare wide literal. Accept exact signed int64::MIN at the unary minus boundary before typed execution.

Decode decimal, hex and binary without losing any source bits. Out-of-u64 literals fail lexing; out-of-signed values fail during contextual checking. VM and Cranelift consume a checked uint64 Constant for the wide leaf. Existing effect/visitor leaf cases do not need a second numerical implementation. Verify full byte spans and formatting, and physically exercise a default Windows PE.

## Non-goals

New suffix syntax, arbitrary precision, default unsigned inference, widened signed arithmetic, generalized numeric cast changes or typed generic specialization.
