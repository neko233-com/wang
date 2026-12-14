# Verification

Detached Windows x64 baseline 4b341e1. After regenerating COFF, the erased
generic method printed 1.25 and false on VM, but strict native rejected its
uncontextualized print argument as <generic>. Adding the existing marker
formerly yielded E_GENERIC_DECL.

Six affected core tests and two focused AOT tests passed. AOT confirms an
actual local method signature with I64 receiver followed by concrete F64
or I8 operands and matching return, with no compiled erased template.
One tracked Wang fixture passed in both strict VM and self-linked PE, zero
unsupported. It covers separate nominal owners with one short method name,
receiver evaluation once, and reading a bool field through a concrete clone.
No full workspace test or cross-platform execution was run in this lane.
