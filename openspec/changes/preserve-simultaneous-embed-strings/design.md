## Storage by lifetime

- An iterator pair uses two independent strings on the issuing opaque engine. Both outputs are formed after the handle and cursor are validated. The next call on that engine still ends their documented lifetime. Another engine has distinct storage.
- Extern arguments borrow the existing immutable string data owned by the VM's argument slice. Constructing later descriptors cannot move that data. Callbacks must not retain those views. On success, conversion copies the returned text before leaving the call, including a view of an input argument.
- String lengths count bytes. No terminator scan or lossy character conversion is added. The single-value conversion still uses the caller's own result storage.

## Validation boundary

Run only the corrected candidate with ordinary inputs. `string_lifetime` uses the exported ABI for map, object and sequence iteration, simultaneous UTF-8 views, embedded NULs, empty strings, status propagation and recovery. The separate C11 host `tests/embed-string-abi.c` links the matching DLL import library with `examples/embed/wang_embed.h`; it checks two live engines and echoes the first argument from a registered callback. Both check status, byte count and presence before reading nonempty output, and do not inspect expired strings.
