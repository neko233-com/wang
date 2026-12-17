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

The V2 cache is a fixed four-entry table: two buckets with two ways each
under the OS-known Local AppData directory. Bucket placement uses only a
hash of the canonical checked package root and exact entry path, never a
path supplied as cache configuration. A rebuild refreshes its root's own
way before evicting any other root. A free or corrupt way is preferred to
eviction; when the bucket fills, replacement is deterministic. Multiple
project roots can therefore remain warm after a shared dependency edit: any requested root still gets a fresh
whole-root check, but only changed or evicted entries regenerate native code.
Resource files absent from the checked source closure do not affect the key.
Placement never admits a hit: both the stable scope and the complete checked
key above must match the authenticated entry, including roots with the same
package name. Other variants of one root/entry may replace that root's way.

Lookups probe at most two fixed names, not a directory sweep or an external
index. The same user-scoped Windows DPAPI and framed SHA-256 checks protect
each entry. The compiler validates the Win64 relocatable COFF and metadata;
stages are bounded, exclusively created, synchronized and read back before a
same-directory replacement. A nonblocking per-bucket writer lease excludes
two cooperating publishers. No more than four bounded entries and four
bounded stage files (under 131 MiB logical total), plus two empty lease
files, are created by this version. The old V1 directory is neither read
nor cleaned. Placement considers an absent way or a completely read bounded
regular file without a valid authenticated record recyclable. An unavailable,
oversized, redirected, non-file or partially read way is never a victim.
If a way is unavailable, the writer can still refresh its confirmed own way
or recycle a confirmed vacancy, but will not evict an authenticated peer:
the unavailable way could already belong to this root.
This private AppData cache coordinates cooperating writers; a held read
followed by pathname replacement does not claim protection from arbitrary
same-user execution or replacement of the compiler executable. Foreign,
malformed, stale, oversized, unavailable and evicted entries are ordinary
misses. Bad cache data never authorizes a
stale build; the existing compiler and link run instead. Occupied stage
names or a busy lease may skip cache publication without blocking a build.

### Closed signed scalar fragments on a whole-object miss

The same opt-in command can reuse a few small machine-code leaves within
one checked program when the complete object misses. It still reads and
checks the whole current graph, lowers each candidate to current Cranelift
IR, rebuilds the current object and metadata, and links a new PE. Only a
verified ordinary Win64 Int64 free function with up to two plain parameters
and a short single block of constants, addition, subtraction, multiplication
and return is eligible. Candidates must retain the exact stock Win64
RBP prologue/epilogue and two matching internal frame records. No
additional frame storage, spills, saved registers, calls, control flow,
memory, tasks, globals, relocations, trap paths or probes are admitted.
The ordinary object and PE retain their existing unwind emission policy;
this does not add unwind metadata or verify OS unwinding. Existing
project authorization and the complete-object key are unchanged.

Fragment admission binds the exact compiler, selected configuration and
policy, CPU/ABI, module bytes and canonical current lowered function.
The compiler-owned bank authenticates the record and payload before
reusing the already emitted bytes; it is not an import format or a
sandbox against the same user. Missing, unavailable, malformed or stale
fragments use the regular backend. The bank shares the existing finite
writer/stage names; its four small published records add under 100 KiB
logical data. No other host, target, or non-incremental route uses it.

Under WANG_AOT_TIMING, scalar-leaf-backend reports reused fragments and
newly compiled fragments retained in this narrow bank. The counts do not
include ordinary calls/functions ineligible for the bank, do not count
whole-object hits, and are not per-module semantic caching. The focused
scalar_leaf_codegen_reuses_only_unchanged_branch_inside_one_checked_native_root
case exercises dependent versus independent leaves in one actual linked
graph, compares same-input cached and uncached COFF and linked PE bytes
(including the existing exception directory), checks a frontend refusal
leaves the old products, and checks an invalid cache record recompiles
rather than injecting its bytes.

**Focused Windows x64 evidence.** On Foshan, changing only the dependent
leaf in the same three-module graph reduced newly compiled eligible leaves
from 2 to 1 and increased reused leaves from 0 to 1. For the identical
edited source, the cached and uncached builds produced byte-identical COFF
and linked PE, including the existing PE exception directory. A damaged
bank was a miss and recomputed both leaves. The focused fixture completed
in 1.606 seconds; that is not a speed measurement for the compiler or a
release benchmark. It exercised actual Cranelift AOT and native linking
with an isolated authenticated TestIdentity store, not stock CLI execution,
Windows DPAPI or launching the PE. It does not verify general per-module
checking or incremental code generation.

### Tiny A/B verification

Use the focused `native_cache::tests::native_root_cache_reuses_unrelated_coff_after_declared_dependency_edit`
test on Windows to place two tiny declared roots in the same bucket without
touching the production AppData cache. The client imports a declared local
package; tools do not. The fixture stores real cold COFF and reflection for
both roots, reopens the cache with fresh checked sources, verifies a resource
edit does not disturb the exact source key, then changes one byte in the
client's dependency body. Client must miss and emit different COFF; tools
must hit with its exact unchanged object, metadata and on-disk entry. A
broken imported signature must fail before any use of the old cache. Run
`native_cache::tests::native_root_cache_full_stages_leave_existing_entries_unchanged`
in the same local group to test fixed abandoned-stage capacity and deterministic
eviction; do not use a large, sparse or production project fixture.
These tests do not claim that output executable/manifest publication
is atomic on arbitrary output I/O failures, or that any portion of one
monolithic object skips type checking, lowering or code generation. Hosted
runtime object caching is separate.
