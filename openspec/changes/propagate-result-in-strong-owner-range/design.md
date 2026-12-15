The proof records whether the current lexical block is outside a range, in
a nonnested signed int64 range, or within some other range context. The
only new admission is the first of the existing immutable propagation
binds under the signed exclusive range context. The checked Body still
determines scope and transfer; the AST binding ID and operand must match
the existing propagation plan. The helper must be the same narrow
private synchronous scalar leaf; it cannot receive any owner. There is
still at most one static propagation site in the whole proof. Multiple
iterations may reach that same site; addresses, flags and data remain
per evaluation.

No emitter changes. Err returns through cleanup of all currently live
slots and has no backedge. Ok keeps the current outer owner on the
latch; iteration-local owners leave their lexical block before the
next iteration. An empty range sees the still-live initial value.
The existing acquire-first replacement and range poll/transfer order
are unchanged. Nested/unsigned/narrow ranges, while, tasks, arbitrary
functions, alternate carrier or escape/lifetime policies are not
admitted by this change; the previous non-loop contract remains.
