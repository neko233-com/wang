## Syntax and type boundary

`let value = Result.Try(input);` and the same form with local `var` consume one already typed scalar Result operand. An explicit binding annotation must equal the input Ok payload type. The ordinary synchronous non-generic function must return an inline Result with exactly the same Err type. Existing source namespace/alias shadowing and contextual sum construction are unchanged. A wrong operand, return, or position is diagnosed before execution.

## One checked control plan

The statement plan keeps source and enclosing Result codecs. VM evaluates the operand once, binds the decoded success scalar or returns a new inline word through normal lexical Flow::Return. Cranelift emits one checked discriminator branch and uses ordinary function cleanup on the failure edge. Input and output Err tags need not be at the same bit; the preserved payload is masked then tagged for the enclosing shape. Success values use their checked boolean/signed/unsigned nature. Neither backend copies a reference, dynamically coerces the scalar error, or allocates a Result object.

No postfix operator, arbitrary nested expression, generic propagation, async, exception or task-resumption semantics are introduced. The scoped task visitor explicitly rejects this ordinary return edge.
