## Context

The VM validates dynamic class identity or implemented interface against the current checked project. A native `any` does not carry a universal discriminant. An object header is not a safe discriminator for a value whose origin is unknown.

## Goals / Non-Goals

Support normal local class and resolved reflective construction, including existing interface dispatch. Reject uncertainty rather than guessing from a field, variable, display name or register width. Do not change general casts, JSON handling, field mutation, dispatch code, runtime representation or the validity checks for reflection defaults.

## Decisions

1. Populate a per-function map only with SSA results of the ordinary class and checked reflective constructor paths, after field initialization. Store the concrete checked definition key, not the contextual type of the binding. No propagation based on parameter types, loaded slots, call results, block parameters or names. A direct alias that still has the exact same SSA definition needs no copy or extra runtime metadata.
2. The checker can coerce an explicit class result to an interface. Check the written target in its own module (or checked import alias), as well as the effective checked result. Require an ordinary definition, not a value struct, a generic instance or an interface as origin. Admit exact class identity or an actual interface in that definition's implementation list. No persistent identifiers are derived.
3. Do not probe the word or manufacture a default. A missing or inconsistent proof returns `E_NATIVE_ANY_CLASS` at lowering, before object emission. Static class and interface use, the separate literal string proof and the ordered JSON gate are unchanged.
4. The optional Windows object cache keys on the complete compiler executable digest, checked source fingerprint, ISA and pruning (`native_cache.rs`, `native_cache/windows.rs`). Its protected store cannot ordinarily reuse an older compiler's product under the new key. A hit skips lowering; this is not revalidation on hits, a cache experiment or a change to the same-user trust model.

## Risks / Trade-offs

The restriction can reject valid dynamic data. Carry the typed reference across those boundaries or deliberately use the VM; do not fall back silently. A broader solution needs a tagged representation and explicit ownership. No promise is made for unproved dynamic projections, all possible text producers, other platforms or universal typing of generic containers. Roll back by withholding the native feature, not by claiming an unchecked identity conversion is supported.
