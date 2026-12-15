# Focused verification plan

Use one FOSHAN Windows x64 checkout of the reviewed candidate. These are planned checks, not results.

1. Run `cargo test --locked --offline -j2 -p wang-core --test f2_option_strong_temporaries -- --nocapture --test-threads=1`. Check the three named tests for caller-relative positions, unproved targets and constructor shape. Metadata variations are inspected only; never execute a modified project.
2. Use a single default CLI built for that candidate. Copy only `tests/f2-option-strong-temporaries.test.wang` as `main.wang` into a fresh source directory. Run the source, build a library, self-link the Windows x64 executable, run the isolated ABI2 archive without any loose Wang source, then run the executable. Use independent clean caches and pre-enrolled bounded Jobs with both output streams drained and no surviving members.
3. The three executions must exit zero and print exactly `scalar Option cleanup passed` followed by one LF (29 bytes). Allow only the normal cold-archive banner on stderr. The fixture observes an earlier clone while a later argument is evaluated, restores weak counts after Some and None, distinguishes zero, preserves -4000000000, and observes the Rc owner expire outside its scope. It does not measure allocation bytes, all cleanup paths or asynchronous behavior.
4. Run `openspec validate release-scalar-option-temporaries --strict --no-interactive` and `openspec validate ownership-memory --type spec --strict --no-interactive`.
