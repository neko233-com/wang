## Decisions

Normalize the original token text as before, validate the binary64 value
under the existing finite-literal rule, and independently parse binary32
from the same spelling. Keep both in the lexer/AST payload; neither is
serialized as runtime AST. A directly checked float32 literal widens its
already-rounded binary32 value into the usual binary64 carrier. Other
literal contexts and annotation values keep binary64.

Do not change the unary operator, numeric type selection, existing cast
IR, runtime bindings or archive header. Finite binary64 source tokens
can still overflow to signed infinity at binary32 width.
