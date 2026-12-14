## Decisions

- Lower every checked source instruction. Cache the first stop ordinal (inclusive) only for return, resolved loop jump, or a plain lexical scope that ends in such a transfer. Preserve the full body and its inspection projection.
- Include the transfer and its expression/cleanup. Use the same prefix in VM, native emission and native call collection. For branch and loop statements, always allow following code conservatively, even if a particular runtime condition does not fall through. A break/continue only stops its nested lexical path, not the surrounding loop statement or its caller.
- Keep calling convention and current per-function root ordering. Initializer roots and return-operand references stay live; optionally report the absence of dropped function objects and separately verify actual excluded bytes.
