## Context

The class catalog contains object declarations, not value layouts or generated generic instances. It is sorted for deterministic output. Sort order is not a rule for choosing a declaration. In particular, neither a missing annotation nor a repeated annotation can decide between two classes.

## Decisions

1. Share the existing class selector for bare names, one optional `type:` prefix and exact checked keys. Resolve the class namespace before falling back to functions and globals. Abort on ambiguity, not on absence. Explicit `fn:` and `global:` bypass class resolution. Keep existing function/method/global ordering. Keys are local to a checked graph and cannot be persisted as source identities.
2. Use the same fallible selection for VM strings and infallible Rust readers. Rust readers have no error channel and return no match on ambiguity; the VM reports the error. Matching declarations retain their annotation order, duplicates, first-annotation semantics and key normalization.
3. For native code, compute class conflicts before dropping empty metadata rows. Keep both class sources, including when every result would otherwise be empty. Do not count a shadowed function/global as a conflict source; its own qualified row can still require it. Reuse the current first-selector guard and evaluate each computed expression once in source order. This adds class grouping to declaration projection and an alias table only where conflicts participate. Module refusal stays ahead of emission.

## Migration and limits

Use a unique reflected class name or expose a uniquely named schema. Use a kind prefix only to select a different namespace, not to distinguish two classes. No generated key becomes a portable identifier. Existing source archives are checked again. Rolling back the source change restores first-match behavior. Rejected Wang programs are not run in this gate.
