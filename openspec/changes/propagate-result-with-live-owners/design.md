## Decision

Pair the source binding and operand ID with the checked PropagateResult plan. Accept only a direct private same-module synchronous target, with exact scalar parameters and every path returning its actual resolved Ok or Err constructor. Conditions in this leaf are copied operands; there are no general nested calls or global reads. The caller can pass copied payload reads but no owner or loan. Keep the old local replacement proof, including its image-level exclusions.

The one allowed binding is not mutable or under a range. Both layouts are equal and do not carry any owners. Codegen and VM execution use the existing ordinary Result return paths. The native cleanup list already reads the current Cranelift slot, rather than the initializer Value.

## Not included

No arbitrary call graph, escaping, forwarding, direct return-wrapper admission for the replacement proof, parameter-owned replacement, loops with propagation, task/Trap/Panic protocol or additional platforms.
