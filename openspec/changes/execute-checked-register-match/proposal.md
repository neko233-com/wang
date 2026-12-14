## Why

Ordinary scalar source matches (such as dispatching a game action) already execute correctly in the structured VM and native code, but prevent an otherwise supported function from using the verified private register VM.

## Change

Admit a bounded exact-scalar MatchPlan with a final unguarded wildcard. Capture its subject once; test patterns and optional Boolean guards in source order and write only the winning result before joining. Reuse existing verified register operations, typed expressions, limits, and runtime. Other match forms retain the existing structured route.

No syntax, wire bytecode, native ABI, or new runtime representation.
