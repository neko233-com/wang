## Why

The Win64 SIMD contract has independent receipts for layout, arithmetic,
raw transport, tails and reduction, but not one frozen ordinary Windows
source/ABI2/PE matrix. The full signed byte-window path also accepts
unresolved generic buffer operands through contextual coercion; the
full float path already checks concrete buffer identity.

## What changes

- Require the checked ordinary full SIMD buffer and offset boundary
  consistently for both lane types, preserving normal checked widening.
- Check the full native offset before narrowing or touching payload
  bytes, then authorize the complete logical window.
- Use one bounded fixture plus exact checked and native structural
  tests to verify the existing contract, not a new public SIMD API.

Other targets, public ABI, execution roles, optional acceleration and
the formal release count are not part of this change.
