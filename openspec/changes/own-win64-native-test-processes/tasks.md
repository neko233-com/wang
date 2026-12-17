## 1. Implementation

- [x] 1.1 Specify file ownership and expose the optional positive Win64 native budget.
- [x] 1.2 Admit atomically, drain both streams and verify owned cleanup on every exit.
- [x] 1.3 Keep file errors separate from test results and retain the original diagnostic.
- [x] 1.4 Add bounded CLI, finite descendant and concurrent file fixtures.

## 2. Windows x64 focused verification ([revision-bound evidence](verification.md))

- [x] 2.1 Run `openspec validate own-win64-native-test-processes --strict`.
- [x] 2.2 Run `cargo test --locked --offline -j2 -p wang-cli --bin wang native_test::` (3/3 at `5e6b758`, not rerun after creator-only fixes).
- [x] 2.3 Run `cargo test --locked --offline -j2 -p wang-cli --test native_first_failure --test native_process_owner -- --test-threads=1 --nocapture` (4+4 at `8a2eb24`) inside an independent bounded Windows Job. Verify the guard never fires and final active count is zero.
- [x] 2.4 Record the tested revision, exact CLI digest and observed ownership/exit evidence before acceptance.

## 3. Integration

- [x] 3.1 Verify the two real CLI paths against the W31 runtime at `66d9cf0` (2 passed, 5 filtered). Record its own hashes and Job evidence in [verification.md](verification.md); no additional unit or release claims.

## 4. Stock watchdog follow-through

- [x] Give the stock Win64 native runner a finite default and bound retained output of each image.
- [x] Add focused default/override assertions and a 64-byte-cap owned-image fixture. Earlier revision receipts above do not cover this follow-through.
- [ ] On the matching Windows candidate, run the narrowly filtered native runner unit and owned-process fixture group once in a bounded outer Job. Verify the original diagnostic, real Job retirement, no overlap with unrelated processes, and cleanup of owned test scratch.
