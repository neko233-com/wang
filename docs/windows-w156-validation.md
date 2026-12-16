# W156: signed App ownership and private Win64 COFF labels

Foshan Windows x64, two focused in-memory checks. No full regression, GitHub Actions, cross-platform run, or formal sign-off.

- The explicit Rust-owned Win64 App path authenticates the first ordinary App archive and later offers before loading or mutating live state. The test exercises valid replacement and warm state, wrong audience, corrupt data, unsigned data, mismatched inner target, and capabilities outside the externally provisioned ceiling. A refused offer does not replace an independently accepted pending offer. A release sequence is signed metadata, not a durable rollback policy.
- The optional standalone Win64 Rust compiler entry point deterministically renames eligible nonpublic symbols that already have local linkage. The test verifies actual COFF names and relocation/text invariants, retained public and externally bound symbols, collision/refusal, and deterministic emission. It does not prove linked-PE parity, supply a CLI switch or change other build paths. Source fields, schemas, hot identifiers and actual linkage keep their existing identity.

Both exact harnesses passed with 48.58 ms of overlapping process lifetime. Both exited normally, closed both streams, left no active processes, and had their empty scratch folders removed.

This does not certify encrypted client delivery, a C Embed or CLI protection path, full obfuscation, or mobile code updates.