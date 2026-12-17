# Ordinary App C SDK rollback (Windows x64 MSVC)

Opt in to this C consumer alongside the existing grouped D07
"wang-embed / d07_client_archive" source tests. The Rust compile plan only
produces Cargo artifacts; it does not compile or run this separate C consumer.
The existing hosted-idle C assay selects the *server* archive and different
DLL. Do not relabel it as this App check or skip the App assertions.

1. Pin the source/tree and the exact CLI, x64 MSVC compiler, SDK header, DLL,
   and "wang_embed.dll.lib" from the approved same-source Embedding SDK.
   Keep the matching header and import library together. Do not link the
   Wang static library or use an ambient installed DLL.
2. In three fresh owned project directories use the existing
   "tests/fixtures/d07-client/main.wang" as "main.wang". Use "logic-a.wang",
   "logic-b.wang" and "ordinary_app_rollback_logic.wang" respectively as
   "logic.wang". Use the pinned CLI's ordinary
   "build-lib <absolute-main.wang> --target app -o <absolute-archive>"
   for each. Keep the inputs exact and each archive in 1..4096 bytes;
   the C reader checks both the declared length and physical EOF.
3. In the pinned x64 MSVC environment compile
   "ordinary_app_rollback.c" as C11 with "/nologo /std:c11 /W4 /WX /MT",
   "/I<owned-SDK>", "/Fo<owned-object>" and "/Fe<owned-executable>",
   and the absolute SDK import-library path. Keep one copy of the pinned
   "wang_embed.dll" beside the executable in the owned output directory.
   Verify the executable imports the checked v1 Embed C symbols from that
   DLL (and not "wang_host.dll"); the fixture checks the actual loaded DLL
   path against its fourth argument before calling anything.
4. Grouped execution is pending a separately admitted ordinary App producer
   or adapter that proves pre-execution Windows Job containment for this exact
   C PE, with closed stdin, an otherwise empty owned working directory, and a
   ten-second cap. Do not launch it directly or reuse the server-only hosted-idle
   harness. Pass absolute paths in this order: App A, App B, failing App,
   pinned DLL beside the executable. The producer must capture natural exit 0,
   exact ASCII stdout "ordinary-app-c/1 ticks=42,44,49,54,59" plus one LF,
   empty stderr, physical stdout/stderr EOF and no live Job members.
   "scripts/lib/windows-job-evidence.psm1" only validates an already held
   receipt; it neither launches nor contains a process. Reclaim only the
   owned temporary inputs/outputs under the group's cleanup rule.

The third archive must be a valid ordinary App archive, not a corrupted
file: its initializer reads the already prepared local module value and
fails. The C process requires a synchronous runtime diagnostic naming the
failed "poisoned" global, verifies the old code and hot value after refusal
both before and after B commits, replays B once, and shuts down the engine.
The deliberate malformed cold candidate separately checks compile refusal.
This is not a signed/encrypted update, a DLL-unload certificate, or platform
sign-off. Source only until the grouped Windows run produces a receipt.
