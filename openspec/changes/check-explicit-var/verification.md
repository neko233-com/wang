# Verification

Windows x64 detached worktree with the read-only borrow change present.

- Offline workspace type check; 31 targeted core tests, 13 CLI regressions,
  and one native object linkage test passed. The core editor/formatter regression
  and the real `wang editor` CLI return the var parameter declaration and references.
- The var fixture passes format and ownership check; strict VM and self-linked
  Cranelift each passed both tests without unsupported cases. This includes
  observed mutation, nested operand ordering, repeated borrowing, taking after a
  borrow, and deterministic failing-task cleanup with no later caller effect.
- The native runtime rebuilt; 167 OpenSpec items pass strict validation.
- Pinned Rider/VS Code/OpenIDEA submodules are not initialized on this machine.
  Their host packages and UI were not changed or tested.
