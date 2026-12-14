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
- The reader must be a named same-module ordinary synchronous `fn(memview) -> int32`. Its body is checked: it can use Len, Get, or an indexed read of that view plus local integer/boolean computation and control flow. No reassignment of the view, retention, stores through it, global access, other calls, task creation, or dynamic/function-value reader is supported. The window is not a first-class borrow.
- Native uses the existing byte descriptor on the caller's stack, with no payload copy or heap descriptor allocation. VM holds the same backing bytes through its existing reference-counted window descriptor, which itself may allocate. Neither path exposes pointer addresses.
- Ordinary raw `View`/`Sub` can still write through and escape; `Slice` still copies. Existing Pack/SoA byte views keep their behavior. This is not a generic `Span<T>`, FFI contract, or default borrow checker.

Compiler rejection codes: `E_READ_WINDOW` (shape or reader signature), `E_READ_WINDOW_OWNER` (ownership/provenance), and `E_READ_WINDOW_READER` (reader effects).
