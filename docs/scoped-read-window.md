# Checked byte windows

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

- The owner must be a local initialized independently with a byte literal or `Bytes.New`. Its own direct Len/Get/Set/index operations do not expose the buffer. A built-in `owner.Slice(start, end)` returning `byte[]` copies data and preserves this existing proof, unless a bound exposes the owner. Both bounds are checked in order. Taking an alias or raw view, passing the buffer to an unknown call, or storing it invalidates this proof on the affected path. Replacing the local with a new independent buffer reestablishes it.
- Bounds are evaluated in order before the borrow. They must be nonnegative and ordered, inside the owner, with a length that fits int32. An empty window at the end is valid. A bad range fails before the reader runs.
- The reader must be an ordinary synchronous `fn(memview) -> int32`, named directly in the same module or as `alias.reader` on an unshadowed import. The imported reader must be public and have a checked Wang body. Imports resolve to the selected module even if another module exports the same name.
- The selected body can use Len, Get, or an indexed read of that view plus local integer/boolean computation and control flow. Exact checked integer or Boolean `match` expressions may use same-type constants, Boolean guards, and a final unguarded `_`. Every subject, pattern, guard and result is checked, even when a branch cannot run. Other patterns and newly created views stay outside the proof. It may not reassign, retain or write through the view, access globals, call another function, or start a task. A dynamic function value, generic reader or foreign function is not supported. The window is not a first-class borrow.
- Native uses the existing byte descriptor on the caller's stack, with no payload copy or heap descriptor allocation. VM holds the same backing bytes through its existing reference-counted window descriptor, which itself may allocate. Neither path exposes pointer addresses.
- Ordinary raw `View`/`Sub` can still write through and escape; `Slice` still copies. Existing Pack/SoA byte views keep their behavior. This is not a generic `Span<T>`, FFI contract, or default borrow checker.

See the [Windows source, archive and PE proof](../openspec/changes/admit-checked-match-in-read-windows/verification.md) for a nonzero-offset byte dispatch and its allocation control.

Compiler rejection codes: `E_READ_WINDOW` (shape or reader signature), `E_READ_WINDOW_OWNER` (ownership/provenance), and `E_READ_WINDOW_READER` (reader effects).

## Scoped exclusive writes

`Bytes.WithWriteWindow(owner, start, end, writer)` uses the same range, storage,
and fresh-owner rules. The writer explicitly borrows the selected view for
one synchronous call; the owner itself need not be rebound.

```wang
fn patch(var w: memview) -> int32 {
    if (w.Len() == 0) { return 0; }
    w[0] = w.Get(0) + 1;
    return w[0];
}

fn main() {
    let owner = b"ABC";
    AssertEq(Bytes.WithWriteWindow(owner, 1, 2, patch), 67);
    AssertEq(owner[1], 67);
}
```

The only additional operations inside the writer are a standalone
`w.Set(index, value);` and a simple indexed store. Both the index and value
must satisfy the same local scalar rules as a reader expression. The target
must be a direct plain `fn(var w: memview) -> int32`, public when imported.
It is not a general-purpose mutable parameter: no other call, function value,
forwarding, retention, nested callback or suspension can carry this loan.
An unrelated old raw view may survive a fresh rebind of its former local:
it still refers to the old buffer. It cannot observe the new owner's writes.

The bounds run once in source order before the loan. The complete range
is checked before entering the writer. For compatibility, the shared range
guard reports **`read window range out of bounds`** for both operations.
This is not transactional: a later failure inside the writer does not roll
back earlier valid stores. No new raw-view lifetime, resize or FFI guarantee
is implied.

Write diagnostics: `E_WRITE_WINDOW` (shape or signature),
`E_WRITE_WINDOW_OWNER` (provenance), `E_WRITE_WINDOW_WRITER` (effects),
`E_WRITE_WINDOW_TARGET` (ordinary direct invocation). Existing var parameter
diagnostics still apply to callable values and unrelated declarations.

## Growing an unexposed buffer

Use `Bytes.TryGrow` **before** taking a raw view. It accepts only an immutable
local bound directly from `Bytes.New`. The result must also be a `let` at the
top level of the same ordinary synchronous non-generic free function. Pass
an int32 local or a fitting integer literal. For example:

```wang
fn main() {
    let data = Bytes.New(2);
    data[0] = 255;
    let ok = Bytes.TryGrow(data, 5);
    Assert(ok);
    AssertEq(data[0], 255);
    AssertEq(data[4], 0);
}
```

Growth keeps the same owner, copies the prefix and fills the added bytes
with zero. Equal length succeeds without a change. Smaller lengths and
reported reservation failures return false without a change. Hosted malloc
failure can abort; this is not a portable out-of-memory recovery guarantee.

Direct byte reads and stores, completed checked windows and a checked
[Slice snapshot](../tests/byte-slice-owner.test.wang) are compatible with
another growth request on the original owner. A snapshot cannot restore
lost permission, and the copy itself is not an eligible origin for a
checked window or growth. A raw view, alias, erasure, field store or
ordinary handoff on any reaching path ends permission for that allocation.
The checker does not restore it when an alias leaves scope. A fresh
`Bytes.New` binding can grow independently. There is no runtime generation
test, no change to fixed buffers or existing raw views, and no dynamic
caller permission. See [the healthy consumer](../tests/bytes-grow.test.wang).

Diagnostics: `E_BYTES_GROW_OWNER` (origin or exposure),
`E_BYTES_GROW_LENGTH` (operand shape), `E_BYTES_GROW_SITE` (context).

## Raw views and async code

A raw `memview` cannot be a direct parameter, result or expression value
of an `async fn`, including methods (`E_VIEW_ASYNC`). This also rules out
a temporary such as `bytes.View().Len()` in an async body with no `await`.
There is no proof that a raw borrow ends before a possible suspension.
Use `bytes.Slice(start, end)` for an independent copy, or keep `View` and
`Sub` in a synchronous helper and return a scalar, as in
[`async-view-boundary.test.wang`](../tests/async-view-boundary.test.wang).

The same rule covers a type that can carry a raw view through visible
storage. This includes arrays, collection elements, either side of a map,
channels, references and concrete class fields, even through cycles and
even when an async method never reads its implicit receiver. A class
holding `List<byte[]>` does not carry a view just because another module
declares a same-named class holding `List<memview>`.

The check uses resolved types before conversion to `any`. It also rejects
a proven raw view returned through exact same-module synchronous helpers
with one return expression, including a direct `any` identity. An
independent copy or a scalar is not a view. A direct same-module constructor
return can also prove that the sole readonly `any` field of a concrete class
stores a view. Only that producing call is rejected, not the class type.
This does not recover arbitrary
erased values, follow mutable aliases or fields, infer dynamic interface
implementations, follow pointers or prove the lifetime of a growing
buffer. A function reference's signature does not itself store its
arguments. These are limits of the check, not permission to transfer
hidden borrows. The synchronous window rules above still apply.

On Windows x64 MSVC the structured VM additionally checks the actual
local roots at a checked ordinary Task Join when `await` is the entire
statement or the whole local initializer. It checks after evaluating
the Task operand once and before looking up or waiting on that Task, so
a synchronous operand that modifies a nested `any` field through an
alias cannot hide a view. A proven raw view is `E_VIEW_ASYNC`. Foreign
pointers, inaccessible storage and exceeding the finite root, node,
edge or depth bounds report `E_VIEW_ASYNC_UNPROVEN` instead. Independent
bytes do not borrow the original window. There is no heap-wide scan or
change to synchronous `await`, native execution, compound-expression
temporaries, other frames, or worker-copy and resume-slot rules.
