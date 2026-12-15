## Decisions

- Use a checked constructor identity plus slot (0 or 1) in the exact cached ordinary body. The checker, interpreter and native lowering consult the same place. An alias resolves to a constructor; it never receives a new allocation or a raw handle.
- VM stores two optional owners in its activation and unwinds them in reverse order; nested calls replace and restore the activation. Both backends snapshot the fixed pair of loans per lexical block. On early exits the containing block's previous loans are restored (or the current invocation is left); returned scalar copies are ordinary values.
- AOT keeps existing per-constructor byte handles in its existing cleanup stack. Each call loads its active owner's backing after scalar operands; spans store only a checked count and offset. Existing growth op14 updates only that owner's stable handle. No new C, helper object, runtime metadata protocol or ABI.
- Keep one simultaneous window per owner, and existing exclusive/read admission checks. Two owners is a bound, not a generic borrow planner. No claims about cleanup after process termination.
