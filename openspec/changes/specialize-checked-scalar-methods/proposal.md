## Why

After the baseline COFF runtime is regenerated, a generic class method can
return an unconstrained float64 or bool to the VM, but a direct strict native
print fails on the erased result. Existing Specialize cannot mark a method.

## Change

Reuse checked scalar instances for direct nominal class methods with a single
scalar type parameter, under the current syntax. Allow an existing bool-field
read on self as a branch condition. No interface or generic-class dispatch,
receiver mutation, new calling convention or changes to unmarked methods.
