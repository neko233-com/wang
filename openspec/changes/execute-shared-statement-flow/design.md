## Context

Functions are checked once, but the VM used source statements and Cranelift separately reconstructed loop edges. Existing expression instructions and resolved expression IDs remain the operand contract.

## Decisions

- Associate an immutable statement body with each checked function definition. Clones share a lazy cache; reloads obtain their own checked function and cache. No process-global map, persisted IDs, new bytecode file, or independent compiler.
- Represent branches and lexical blocks as structured regions and resolve each transfer to a particular enclosing loop. A while's continue resumes its condition; a range's continue advances its induction counter. CFG inspection projects this structure into the existing JSON view.
- Both backends use left-to-right, single-shot range bounds, signedness from the checked integer type, and a range binding scoped inside the loop. The native induction variable and limit do not occupy source-level names.
- Keep backend-specific representation of values, expression calls, error unwinding, and resource release unchanged except normal lexical scope exit also on VM errors. Existing VM and native cleanup are not presented as fully unified.

## Risks

Validate nested transfers, unsigned bounds across bit 63, nested loop scopes, and reload using the same symbol name. Compatibility is unchanged for well-defined code; previously incorrect unsigned native iteration and variable leakage are corrected.