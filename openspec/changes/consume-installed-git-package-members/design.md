## Decisions

The new `git_package` envelope carries origin, exactly one named reference,
and a canonical subdirectory. The legacy root declaration stays separate so
older tools cannot interpret a subdirectory import as a repository root.
Physical checkout identity and logical package root are not interchanged.
The lock distinguishes a declaration's source and member path; an
independent declaring lock still constrains the exact selected commit.

In a directly opted-in application graph, all Git sources are installed
and named. Reads bind the checkouts' exact local Git directories and check
prefixed input blobs at the pinned commit. Do not acquire, check out, or
run configured hooks. Install/advance repository sources separately. The
source loader checks the declared graph before following source imports.
Nested packages have distinct file owners even if not yet imported by name;
a parent cannot read a child's source through a relative file import. The
installed graph does not mix with local path dependencies. Ordinary local
workspaces and legacy root-only Git projects are unaffected. The configured
cache prefix must be a normal unredirected directory chain as supplied.

## Limits

This does not acquire a fresh virtual monorepo or implement compatibility
version selection, parent-scoped solver graph locks, parallel workspace builds,
or a watch/config snapshot, installed archive, or stable Git symbol proof
for subdirectories.
