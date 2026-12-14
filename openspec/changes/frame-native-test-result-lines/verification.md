# Focused native status check

On Foshan, baseline 85e780e (CLI SHA-256 `91B8639CCBDF9FD0307B05DEDFD9BCB981DCD015CB79E3E7CAFBB18EA975B3F6`), a single `@test fn progress() { Io.Print("step one"); }` passed the VM but `wang test partial.test.wang --native --strict -j 1 -v` reported `incomplete native results: 0/1 (exit code: 0)` and exited 1. Replacing only `Io.Print` with `Io.Println` yielded 1 native pass. Each launch used its own bounded Job and exclusively created scratch directory.

Rebuild runtime assets with `pwsh -NoProfile -File scripts/build-aot-runtime.ps1` before building the CLI. Focused checks for integration:

- `cargo test --locked --offline -j 2 -p wang-cli --bin wang native_test::tests::` checks ordered status consumption, old bare rows, partial text, blank lines, CRLF and rejection cases.
- `cargo test --locked --offline -j 2 -p wang-cli --test native_first_failure native_result_boundary` compares the controlled mixed suite (three passes and one deliberate failure), then verifies only the partial-print pass under strict quiet mode.
- The real Win64 check is independent of the hosted emitter. No other platform is claimed.

In the isolated Windows tree the stock runtime build completed with MSVC 2022 and merged chkstk. The tracked freestanding runtime object changed from SHA-256 `01E405D60A743A35592B18E0BC606DB7FF21FB8621977D1F4899102450B3885A` to `F51732D47CA7D53FCC584E500364B8049931C892CD5B46E86C876E6AEDEE5558`; the new private prefix was present. Only that object is tracked. This receipt is not an integrated CLI pass.
