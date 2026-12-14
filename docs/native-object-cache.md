# Incremental native objects (Windows x64, opt-in)

```powershell
wang build-bin . --no-plugins --incremental
```

This applies to the Windows x64 MSVC freestanding self-linker. The VM, test,
plugin, cross-target, hosted C compiler and default commands are unchanged.
`--fast-compile`, the selected module profile and pruning still apply.

The compiler reads current source, resolves imports against the selected
manifest and exact lock input, and redoes authorization and semantic checking.
Only then can it reuse the **Wang-generated COFF object** and its reflection
evidence. The executable is always linked anew and its pack manifest rebuilt.
A hit skips Cranelift object code generation, not parsing, checking, retention
analysis or linking. Set `WANG_AOT_TIMING=1` to see
`codegen=skipped (native object cache hit)` when applicable.

The private key covers the checked source bytes and import graph, typed
signatures and resolutions, package policy, pruning, exact compiler executable,
and enabled target ISA/ABI/backend flags. A different compiler binary or lock
input cannot hit even if the package version is unchanged. Reordering or
repeating exact names in a module `allow` or `deny` list does not change the
key, including profiles and resolved dependency manifests. Real membership
changes still miss; the selected profile, source/import order and exact lock
input are still bound. This caches one whole object, not individual modules
or functions.

The cache is one bounded slot under the OS-known Local AppData directory. It
does not accept a cache path, shared entries, repo files, or imported objects.
It uses user-scoped [Windows DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata)
with an additional framed SHA-256 receipt and validates the object format.
Arbitrary programs executing as the same OS user are outside the threat model.
An unavailable cache or invalid, foreign, partial or oversized receipt is a
miss, so normal native compilation still works. Changing projects can evict
the previous entry. Hosted runtime object caching is separate.
