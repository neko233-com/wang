Use one sealed adapter compiled only for Windows x64 MSVC. A checked
two-slot shape is separate from the existing zero/one plan. Parsing the
resolved signature yields one concrete numeric kind for each positional
argument and the optional result. Convert both runtime values before
consulting the existing provider; ordinary publication permission still
precedes dispatch and is not handled inside this adapter.

The typed Rust compiler emits the Win64 call for the exact selected
`unsafe extern "system" fn(A, B) -> Ret` prototype. One macro expands the
six scalar kinds at each position; the result dispatch selects one of six
numeric returns or void, for 252 possible exact call shapes. Do not merge
signed/unsigned Rust signatures, pad integer slots, duplicate floats as
for varargs, or reinterpret a result from the wrong register. Preserve the
existing integer Value-bit and Float carrier rules; binary32 is narrowed
once on input and widened once after the export's exact f32 return.

No assembly, JIT, ordinary native role, library dependency, calling
convention selection, or executable memory is added. This does not verify
the foreign library's declaration against its binary; supplying the
matching ordinary Windows C export remains the caller's responsibility.
Keep larger positional calls, aggregate layout and callback lifetimes as
separate decisions. Measure the actual matched CLI executable-size delta
and confirm the import set at verification time.
