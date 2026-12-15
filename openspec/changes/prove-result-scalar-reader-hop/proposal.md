## Why

Checked Result validation already borrows an inline Rc or Arc temporary, but only if the observer reads it directly. Factoring a scalar stat read into a private helper currently makes the same recoverable call require a named holding local. The named route works and stays unchanged.

## What changes

Allow one statically resolved private same-module scalar reader at one exact site within an already admitted ordinary Result observer. It may receive exact forwarded strong formals and copied scalar operands. The single returned scalar uses the existing non-retaining proof. No task, dynamic call, ABI, native runtime or ordinary non-Result observation scope changes.
