## Why

The checked result of `Weak<T>.Upgrade()` is `Rc<T>` independently of the weak source. On Windows, the exact same checked program over an Arc-backed weak handle reports `arc` in the source VM but `rc` in the default native executable. A direct inspected payload and count agree; the mismatch is the VM authority attached to the retain, not the backing cell or the initial count.

## What changes

- Preserve the existing local `Rc<T>` result for both backing kinds while keeping the original retain and empty-after-release behavior.
- Keep the VM's local result out of task transport and the C value ABI.
- Cover live counts, clone, downgrade, the last remaining strong owner, checked argument and return boundaries, and VM/default Win64 native parity.

## Impact

VM value/method dispatch, the existing checked VM Rc cast and embedding rejection mapping. No Wang syntax, checked signatures, native layout/symbols, or ABI changes. No automatic cycle handling, reference Option, or new host/hot interface. No additional platform guarantees.
