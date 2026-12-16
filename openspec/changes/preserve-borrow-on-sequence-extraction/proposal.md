## Why

Array and List element removal transfers a stored value without copying the data it refers to. A fresh writable shell can contain borrowed elements, but its removal operations did not preserve that distinction in checked ownership mode.

## What Changes

- Follow the original element through resolved Array and List Pop and Remove.
- Preserve the permissions of the shell, copied scalar results, and methods on user classes with the same names.

## Impact

- Affected specs: language-core.
- Affected code: tracked borrow escape and read-only write checks, not runtime or native lowering.
