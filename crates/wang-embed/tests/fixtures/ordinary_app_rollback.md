# Ordinary App C SDK rollback (Windows x64 MSVC)

Opt in to this C consumer alongside the existing grouped D07
"wang-embed / d07_client_archive" source tests. The Rust compile plan only
produces Cargo artifacts; it does not compile or run this separate C consumer.
The existing hosted-idle C assay selects the *server* archive and different
DLL. Do not relabel it as this App check or skip the App assertions.

1. Pin the source/tree, exact Cargo producer test executable, x64 MSVC
   compiler, SDK header, DLL and "wang_embed.dll.lib" from the approved
   same-source Embedding SDK. Keep the matching header and import library
   together. Do not link the Wang static library or use an ambient DLL.
2. The public "build-lib" command intentionally does not accept "app".
   Use only the separate ignored "wang-embed / ordinary_app_producer"
   fixture, which builds the exact authored two-file input in memory and
   calls the existing Rust "wanglib::encode_for" App route. Compile it
   in the ordinary grouped "cargo test --no-run --locked --offline -j2
   -p wang-embed --test ordinary_app_producer" pass. Under the approved
   process supervisor, run that exact held test artifact once, with
   "stage_exact_ordinary_app_archives --exact --ignored --nocapture
   --test-threads=1" and no other test or consumer.
   Provision one empty owned local fixed-volume directory as both cwd and
   "WANG_D07_APP_OUTPUT" (absolute drive-letter path with exact spelling).
   "WANG_D07_APP_SOURCE" and "WANG_D07_APP_TREE" must be the approved lowercase
   Git commit/tree IDs, and "WANG_D07_APP_INPUT_SHA256" the four independently
   measured uppercase SHA-256 values joined with colons, in order:
   "tests/fixtures/d07-client/main.wang", "logic-a.wang", "logic-b.wang",
   and "crates/wang-embed/tests/fixtures/ordinary_app_rollback_logic.wang".
   Compare the raw bytes to the exact fixture source at the frozen tree
   including its approved checkout newline form; never normalize to fit.
   Only the three fixed App output leaves are created, each 1..4096 bytes
   and reopened in memory for exact ABI 2/source/policy checks before any
   write. The fixture records the archive name, length and digest after
   held readback. This is ordinary unsigned test data, not a signer or
   proof of its own binary provenance. On failure keep any partial owned
   artifacts with the failed receipt; never reuse that directory.
3. In the pinned x64 MSVC environment compile
   "ordinary_app_rollback.c" as C11 with "/nologo /std:c11 /W4 /WX /MT",
   "/I<owned-SDK>", "/Fo<owned-object>" and "/Fe<owned-executable>",
   and the absolute SDK import-library path. Keep one copy of the pinned
   "wang_embed.dll" beside the executable in the owned output directory.
   Verify the executable imports the checked v1 Embed C symbols from that
   DLL (and not "wang_host.dll"); the fixture checks the actual loaded DLL
   path against its fourth argument before calling anything.
4. Grouped execution uses the prepared-artifact-only
   "scripts/verify-windows-ordinary-app-c.ps1", not direct execution or the
   server-only hosted-idle harness. Admit its source and exact reviewed helper
   bytes (pinned Git UTF-8/LF or exact uniform Windows UTF-8/CRLF; no
   normalization), a separately reviewed same-source producer binding, and the plan
   digest before invocation. The adapter accepts "-Plan", "-PlanSha256",
   "-ScratchRoot", and the optional read-only "-VerifyPreparedOnly". The
   plan is "wang-ordinary-app-c-assay/2", fields
   schema/source/tree/producer/inputs; producer and each input pin is an
   absolute canonical local path plus uppercase SHA-256. The external
   "wang-ordinary-app-c-producer-binding/2" binds exact source, tree, Win64 MSVC,
   ordinary App initialization-rollback intent, and the exact kind/digest for
   every fixed role listed in the adapter. A binding attests producer review
   separately; the adapter doesn't compile or infer binary provenance.
   Pin the official SDK package manifest too. Before any Job is initialized,
   the adapter confirms the same-source public Embed v1 DLL/import/header
   lengths and SHA-256 digests against the package manifest and verifies each
   ordinary App ABI 2 contains the exact held "main.wang" and variant
   "logic.wang" UTF-8 source bytes (no newline normalization). For the
   source-only envelope use only the exact producer inputs with no package
   links or custom policy. Independently review its source/tool/job receipt
   and measured files before creating the 13-role binding and plan; the
   producer does not mint or approve them. "-VerifyPreparedOnly" emits only a prepared-input receipt,
   never a launch or runtime receipt. The process path repeats these checks
   on its own held inputs; no old prepared receipt substitutes for them.
   Use only an owned binary directory with "ordinary-app-c.exe" and
   "wang_embed.dll" beside one another. The argv order is fixed: App A, App B,
   failing App, pinned sibling DLL. The fresh cwd and effective minimal
   environment are recorded, stdout/stderr use bounded byte taps, and stdin
   closes before resume. The ten-second root deadline is distinct from the
   bounded completion and failure-cleanup waits. The only passing result is
   natural exit 0, exact ASCII stdout "ordinary-app-c/1 ticks=42,44,49,54,59"
   plus one LF, empty stderr, physical stdout/stderr EOF and zero live Job
   members. "scripts/lib/windows-job-evidence.psm1" validates the receipt;
   it does not launch the process. The adapter removes only its own empty
   cwd after confirmed retirement and never cleans the held producer inputs.
   The adapter and separate producer still require grouped qualification.

The third archive must be a valid ordinary App archive, not a corrupted
file: its initializer reads the already prepared local module value and
fails. The C process requires a synchronous runtime diagnostic naming the
failed "poisoned" global, verifies the old code and hot value after refusal
both before and after B commits, replays B once, and shuts down the engine.
The deliberate malformed cold candidate separately checks compile refusal.
This is not a signed/encrypted update, a DLL-unload certificate, or platform
sign-off. Source only until the grouped Windows run produces a receipt.
