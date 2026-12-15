## Identity and ownership

`ArchiveWatch` still deduplicates actual observations, including failed
decodes, and retains its consumer checks. The CLI's watched path takes
a sealed archive observation instead of reconstructing a file identity.
The sealed value carries the checked graph and the SHA-256 of the
exact bytes used for that decode. The complete checked image never
needs a second path lookup for identity.

The VM alone records its installed archive identity: after a successful
first observed load or preserving observed replacement. Rejection leaves
it unchanged. A successful ordinary installation clears it. The state
does not retain any extra program or runtime resources.

A restored image still reaches and supersedes the pending slot. At the
normal restartable root boundary only, matching the live identity consumes
the inert offer without loading, logging a commit or raising the restart
sentinel. An earlier observation of the same bytes is not enough. If B
already completed installation, a return to A follows the normal
compatibility and installation path.

## Scope and pending evidence

This changes real interpreted `wang run <archive> --watch`, not
ordinary archive execution, source watch, legacy C, native loader/owned
host routing, detached worker procedures, archive format/ABI or download
authority. It does not guarantee observing transient files between polls,
restart an active nested request, or attest OS-level resource quiescence.

The focused Windows gate has two cases under one Cargo command. A finite
same-PID CLI fixture observes the incompatible checked archive rejection,
restores byte-exact A while verifying continuous ordinary and hot output
and no commit notice, then accepts a distinct C and naturally exits. The
in-process controlled observation proves the supersession boundary without
using time as evidence of observation: B is queued, observed A replaces it,
the real VM keeps A's ordinary state, then actual committed B and an
explicit non-archive installation allow subsequent A to install normally.

```pwsh
cargo test --locked --offline -j2 -p wang-cli --test watch_archive archive_restore_live_image --message-format=json-render-diagnostics -- --test-threads=1 --nocapture
openspec validate skip-installed-archive-restores --strict
openspec validate hot-reload-modules --type spec --strict
```
