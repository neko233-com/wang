## Context

The existing checked `wang-tests/1` document distinguishes selectable cases from signature exclusions and includes graph-local module numbers. A file under a filter can contribute zero rows. VM success, native support and ownership cannot be inferred from this document.

## Decisions

- Require successful, diagnostic-free inventories and one explicit supported host. Validate selected rows, group, explicit nullable tags, reason precedence, counts and a distinct-file lower bound. Reject contradictory input before computing differences. Distinct labels are not resolved or opened.
- Index identities using the length of the filename followed by the file and function. Forbid duplicates including same-name different-module rows instead of trusting graph numbering. Diff only runnable rows against all states on the opposite side. The ordinary JSON serializer sorts literal file and function keys. No ordering or hash iteration assumptions.
- Give loss priority over empty selection. Explicitly permitting an empty selection does not permit a skipped-only or excluded-only selection. Avoid iterating or executing any commands from the document.

## Risks and limits

The producer does not identify the root, filter, group selection, profile, compiler version or source revision in the envelope. The user must preserve that context. The same entry/name can hide an implementation change. Syntax failures follow the existing JSON parser. Unknown platforms, nonportable file labels and ambiguous identities fail closed. Use bounded local selections; no streaming, latency or allocation guarantees. Removing this tool and its link does not affect tests or change the discovery format.
