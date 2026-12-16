## Why

Nominal interface dispatch invokes a concrete checked class method without
an adapter. General expression compatibility permits some representations
that cannot implement a declared interface signature.

## Scope

Enforce an exact synchronous callable contract at declaration checking,
and diagnose interface syntax that does not have a dispatch representation.
Do not change general compatibility, runtime dispatch, FFI or generics.
