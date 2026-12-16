# W162: Win64 Queue Float64 parity

The checked Float64 queue equality route now uses the ordinary Win64 native Types comparator as well as the VM behavior. The tiny authored fixture checked logical FIFO, sign-of-zero equality, finite and subnormal values, unequal independent NaN values, same-queue identity, and unchanged lengths. The known unsupported Float32 queue comparison remained rejected by the ordinary AOT proof.

Foshan built only the ordinary Types component for this change; the inherited FS, Sync and Log components were unchanged. The focused VM and AOT link tests passed in concurrent jobs. The resulting new standalone Win64 program also ran once, without source files, and emitted the expected three lines with exit 0 and no stderr. The PE and COFF totaled 29,505 bytes. Jobs were reaped with zero active processes and the exact staged execution copy and scratch directories were cleaned. Canonical evidence was kept.

These are scoped Float64 tests, not full floating-point, Win64, or platform sign-off. No broad regression or hosted CI was used.