# Ordinary immutable Arena copies on Win64 (prospective gate)

Pin the exact tiny `arena-local-strong-copy.wang` and the ordinary Win64
Types source set from one candidate. Use the source-marked Types-only
production build, with the existing strong `wang_ownership` export and
unchanged FS, Sync and Log roles. No C runtime change is expected outside
the one Types include. Compare imports to the existing role set; keep
ordinary stock linking, no plugins or optional runtime role.

Use the same Wang sample for source VM, independently built server ABI2
in a fresh source-free directory/home, and a separate standalone Win64
PE from the stock linker. Expect exactly `arena local strong copy: ok`
and one LF, exit 0, empty stderr apart from a cold install notice, physical
dual EOF and final natural Job Active=0. The two paths through `early`
cover nested alias fallthrough and return; the loop covers continue and
break without retiring the outer owner, followed by End through a copy.

Use the tracked C fixture `crates/wang-aot/tests/fixtures/windows_arena_slots.c`
with the pinned local x64 MSVC `/nologo /O2 /W4 /WX /TC` and `kernel32.lib`.
No patch or measurement hook in the production object. Run the standalone
fixture once with argument `aliases`, not the old 256-cycle mode. Expect
`arena aliases: alloc=2 returned=2 live=0 descriptors=0 refusals=2`
plus one CRLF from default Windows C text-mode stdout (raw 67 bytes),
empty stderr and clean natural exit. Retain allocates no slot backing;
nonfinal release leaves existing data readable; final release returns
backing while the weak slot descriptor remains. A dead frame cannot
acquire an owner. Explicit End detaches slot storage once without consuming
owner counts. Clean only the identified task-owned artifacts after all
cases retire.
