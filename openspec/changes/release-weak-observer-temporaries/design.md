## Decision

Keep the existing direct-call declaration checks, fresh-argument recognition and executable-body walk. Distinguish a weak return from copied scalars, scalar Result and scalar Option. Accept it only for an unannotated, ordinary, synchronous, non-generic free function returning exactly `Weak<int64>` at both declaration and call. Strong parameters must be `Rc<int64>` or `Arc<int64>`; non-strong parameters remain scalar. No mutable or taking parameters.

Every executable return must be a checked zero-argument built-in `Downgrade`. Its receiver must be a local identifier matching a strong formal in both name and exact type. The body walk rejects rebinding that name, storing, forwarding and non-scalar local aliases. It does not generally permit a downgrade as an arbitrary observation. Both arms and the fallback are checked even if a particular call selects only one return. Missing evidence grants no permission to this cleanup path; it is not a new language error.

## Lifetime and scope

Only fresh constructors and clones of checked local owners supply cleanup positions. Named owner arguments remain borrowed. Native direct-call lowering stages these positions before the next operand, captures the call result and releases the staged suffix in reverse. The built-in downgrade already acquired its own weak count, so a released last strong owner leaves an expired but valid observer. An independent strong owner keeps the same payload upgradeable. No new hold or release operation is needed.

This is a normal synchronous return contract. It does not extend the propagation, asynchronous, interface, extension, opaque-call or unwinding rules, prove all ARC paths or measure physical memory reclamation.
