## Decisions

1. Restrict the operation to immutable top-level local bindings of the same
   synchronous, non-generic free function. The owner must be initialized by
   the resolved builtin `Bytes.New`; this is stricter than the window rule,
   which also accepts literals and independent reassignments. The second
   operand is a checked int32 local or an integer literal fitting int32.
2. Reuse the mandatory ownership pass: direct reads and stores by byte index,
   Len/Get/Set and complete checked windows do not expose the owner. Raw
   View/Sub, another binding, erasure, storing or passing the owner lose
   exclusivity. Joins require the proof on every reaching path. Letting an
   alias go out of scope does not restore it. Never grow inside a callback,
   another operand or an async body.
3. Recheck resolved builtin, source identity, function key, original let and
   exact borrowed statement in the checked IR on both lowerings. A separately
   checked body with the same expression IDs is not this authority. The
   ordinary archive reader rechecks source; it imports no proof. Public Rust
   string-based builtin dispatch does not implement growth.
4. VM replaces a Vec in the original Rc/RefCell after reserving and filling
   a new Vec. Private native byte op 14 uses the same 24-byte owner header
   on Windows x64. Allocate length+1 first, copy the original prefix, zero
   through the terminator, publish the new data/len/cap, then return the
   previous data (not the header) to the allocator. No user call intervenes.
   Equality, shrink requests and reported allocation failures do not publish.
5. This is source prevention, not runtime stale-view detection. A generation
   field would require redesigning both whole-buffer views and raw subviews,
   as well as their consumers. Rebinding to unrelated storage is not resizing.

## Limits

A failed Vec reservation or a null from the Windows freestanding allocator
leaves the old contents intact and returns false. The legacy hosted allocator
aborts on malloc failure. This operation does not make initial Bytes.New or
all OOM conditions recoverable. Returning a payload to the allocator does
not guarantee OS page release or recycling of large freestanding blocks.

The Types marker must cover the updated bytes_runtime.inc. An older Types
object is not a compatible producer of op 14. No runtime object is committed
by this source change. This is not a claim about generic Span, FFI aliases,
thread safety, raw pointers, or full flow-sensitive borrow expiration.
