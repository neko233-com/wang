## Why

An opaque field can acquire a raw view through a synchronous alias while the VM evaluates a Task operand. A constructor-only proof cannot see that mutation.

## What Changes

For a whole checked ordinary Join binding or standalone wait in the Windows x64 MSVC VM, admit the evaluated Task and current lexical roots after the operand is evaluated once and before Join begins. Follow only the bounded actual local value graph. Keep unrelated opaque values and copies usable, and distinguish an observed view from an exhausted proof.

## Scope

No whole heap or global scan, no native or continuation activation, and no change to detached copies or synchronous await evaluation. Nested expression temporaries and arbitrary stack frames are not certified by this statement descriptor.
