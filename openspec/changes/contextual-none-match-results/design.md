## Reconcile only the already checked empty constructor

Keep the original ordered subject, patterns, guards and arm checks. After that pass and before the ordinary result join, look at the checked type and `Res::InlineSum` variant/constructor layout of each direct zero-argument call; do not inspect its name spelling. With no new error or enclosing expected type, require all independent successful results to share exactly one scalar Option layout. Set the agreed type and constructor layout together for the empty arms. No expressions are rechecked; existing VM and native lowering consume the same representation.

If no typed sibling exists, retain the existing bool default. Conflicting concrete values, saved locals, user calls, Result, owning Options, annotated bindings, contextual returns, and invalid guard or call diagnostics retain the old rules.
