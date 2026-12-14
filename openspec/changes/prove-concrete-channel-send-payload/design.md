## Decision

Protect the existing contextual coercion while checking a concrete Channel send argument. A match arm, container elements, or an argument to a nested helper can be coerced before the outer expression finishes, so a final expression type alone cannot prove the original payload. Reject before the implicit generic-to-concrete coercion is recorded. Scope this restriction to send operands; leave general legacy generic coercion alone. A destination that contains an unresolved generic type cannot claim that two erased type parameters were the same type; diagnostics request a concrete channel payload instead.

An explicitly heterogeneous Channel<any> remains a legacy dynamic path. An actually specialized or already concrete expression can be sent with ordinary literal and collection context. This change neither proves unrelated earlier conversions through functions/locals nor supplies channel payload identity, synchronization guarantees, an optional receive or a host ABI.
