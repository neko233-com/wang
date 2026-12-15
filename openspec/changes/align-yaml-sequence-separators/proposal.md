## Why

The existing lexer treats ASCII space and horizontal tab as separators, but
sequence dispatch only recognizes a literal ASCII space after a dash. An
otherwise ordinary compact mapping in the order ledger can therefore be
read as the wrong structure.

## What changes

Use the existing ASCII layout predicate for space after the sequence dash,
and for the existing plain-scalar exclusion of that same token. Keep layout
at the start of a line space-only. Cover both scalar and compact mapping
items through the existing ledger consumer without I/O.
