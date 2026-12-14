# Checked read-only byte windows

`Bytes.WithReadWindow(owner, start, end, reader)` reads an existing local buffer synchronously. The range is half-open: `start` is inclusive, `end` exclusive. Only the reader's `int32` result can leave the call.

```wang
fn sum(window: memview) -> int32 {
    var result: int32 = 0;
    for index in 0..window.Len() {
        result += window.Get(index as int32);
    }
    return result;
}

fn main() {
    let bytes = b"ABCD";
    Io.Println(Bytes.WithReadWindow(bytes, 1, 3, sum)); // 133
}
```

- The owner must be a local initialized independently with a byte literal or `Bytes.New`. Its own direct Len/Get/Set/index operations do not expose the buffer. Taking an alias or raw view, passing the buffer to an unknown call, or storing it invalidates this proof on the affected path. Replacing the local with a new independent buffer reestablishes it.
- Bounds are evaluated in order before the borrow. They must be nonnegative and ordered, inside the owner, with a length that fits int32. An empty window at the end is valid. A bad range fails before the reader runs.
- The reader must be an ordinary synchronous `fn(memview) -> int32`, named directly in the same module or as `alias.reader` on an unshadowed import. The imported reader must be public and have a checked Wang body. Imports resolve to the selected module even if another module exports the same name.
- The selected body can use Len, Get, or an indexed read of that view plus local integer/boolean computation and control flow. Exact checked integer or Boolean `match` expressions may use same-type constants, Boolean guards, and a final unguarded `_`. Every subject, pattern, guard and result is checked, even when a branch cannot run. Other patterns and newly created views stay outside the proof. It may not reassign, retain or write through the view, access globals, call another function, or start a task. A dynamic function value, generic reader or foreign function is not supported. The window is not a first-class borrow.
- Native uses the existing byte descriptor on the caller's stack, with no payload copy or heap descriptor allocation. VM holds the same backing bytes through its existing reference-counted window descriptor, which itself may allocate. Neither path exposes pointer addresses.
- Ordinary raw `View`/`Sub` can still write through and escape; `Slice` still copies. Existing Pack/SoA byte views keep their behavior. This is not a generic `Span<T>`, FFI contract, or default borrow checker.

See the [Windows source, archive and PE proof](../openspec/changes/admit-checked-match-in-read-windows/verification.md) for a nonzero-offset byte dispatch and its allocation control.

Compiler rejection codes: `E_READ_WINDOW` (shape or reader signature), `E_READ_WINDOW_OWNER` (ownership/provenance), and `E_READ_WINDOW_READER` (reader effects).
