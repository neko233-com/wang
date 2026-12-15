## Design

- Reuse the checked constructor plan for the actual selected operand. Its
  resolved nominal class and exact implemented interface, not its display
  name, determine the receiver. Admit only unannotated non-generic classes
  with complete checked Boolean or integer literal fields. Resource fields,
  inferred/dynamic sources, and annotated or derived definitions earn no
  additional fact.
- Attach the class only to the matching formal at the existing direct
  synchronous call. The immutable-global route is unchanged. Never follow a
  forwarded parameter, arbitrary expression, extern, extension, async
  function or unmatched selector using this new evidence.
- Scan ordinary operands before selected method reads. Reuse existing
  per-invocation memoization, lexical shadowing, reachability and diagnostics.
  The checker neither constructs a runtime object nor invokes or authorizes
  a method.
- The checker-only fixture uses an earlier ordinary string initializer to
  end the independent constructive prefix. The healthy companion has no
  interface slot to supply an accidentally accepted static receiver.
