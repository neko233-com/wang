## 1. Implementation

- [x] 1.1 Preserve the key and item separately for a successful iteration, without changing the cursor on failure.
- [x] 1.2 Use immutable backing for the complete callback argument group and copy successful return text before the borrow ends.
- [x] 1.3 Add public-entry integration cases and a standalone C host for the corrected build.

## 2. Windows acceptance

- [x] 2.1 Run the focused `wang-embed --test string_lifetime` group under the local process deadline.
- [x] 2.2 Build the matching Windows DLL and run the bounded C11 host against it. Record exact compiler and process outcomes; do not treat Rust-only evidence as a C client run.

Foshan Windows x64: 3/3 public-entry Rust checks; matching DLL 0E0755C73A3FCABA8C8A906595F5922FE5FD9BD36E1272C51F76E4827170F624. MSVC /std:c11 /utf-8 /W4 /WX success, actual C host PID 99720 exit 0, output embed string lifetime: ok, no residual. Only corrected legal inputs ran.
