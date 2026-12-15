## Design

- Lower only the checker's explicit `Inputs::Cast` projection. The checked source
  must be a concrete signed or unsigned integer type, not a raw literal. The type
  of the destination register must equal the conversion target preserved by
  `Compute` before contextual typing. A contextual type that differs from the
  written target does not replace it.
- `CastInteger` has one input and one destination; both widths and signedness are
  given by the verified register kinds. The verifier requires an integer input
  written on all paths and an integer destination. No cast is inserted implicitly.
- The VM applies the existing destination `Integer::wrap` operation to the
  canonical input word. AOT uses the existing destination `wrap_integer` lowering:
  truncate to the written width, sign- or zero-extend smaller values, leave
  64-bit bits unchanged. The checked kind controls later comparisons and result
  interpretation.
- If a graph with a cast also contains a call, range, while, division or remainder,
  keep the original executor. Existing no-cast graphs keep their eligibility.
  Bool, floats, nominal types, erased values and contextual cast widening retain
  their existing paths. No cast adds a trap, checkpoint, runtime test or cleanup.
- Native test wrappers, plugin/hosted execution and checked task frames acquire no
  eligibility. The existing cache remains the sole authority; no new persistent
  graph or archive representation is introduced.
