## Context

After assignment to an interface the expression type can be the interface
key. The checked constructor still identifies the class. Runtime interface
dispatch matches the concrete key and the method, not just the method name.

## Decisions

1. Visit globals once in checked initialization order. Record only non-hot,
   immutable class or interface bindings whose initializer is a checked class
   constructor or a reference to an already recorded global. Follow resolved
   keys; never infer identity from a variable name or a set of implementers.
2. On a reached interface call, require an exact global receiver, its checked
   interface, an explicit implementation and the selected concrete method.
   Keep receiver/argument evaluation in place. Add the synchronous body to
   the existing worklist with its root span, cycle guard and rank comparison.
   A forward read of the receiver itself still fails independently.
3. Only invariant global bindings enter the shared per-function facts. Local
   parameters, factory returns, fields, containers, casts, mutable or hot
   globals and other unproven dispatch do not acquire new targets. This is
   not a general call-site analysis, a whole-program guarantee, or a new
   permission to read unready values.

## Delivery

The change owns the global-initialization checker, its focused Rust suite,
one ordinary Wang fixture and the language-core documentation. Existing
interface contracts still require runtime dispatch. Remove the localized
edge and its proof table together if reverting.
