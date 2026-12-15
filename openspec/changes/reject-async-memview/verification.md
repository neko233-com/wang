# Direct async view boundary: Windows x64 MSVC, 2026-12-15

**Passed** at `4659fc7febf7a1e32793d6d662180198aaf6af22`, tree
`001f4971c36ee222c1d96517cecf515dff5fa5c9`. See the
[shared build and consumer procedure](../check-query-initializer-edges/verification.md)
for the exact Cargo selections, isolation and default CLI provenance.

- The four `async_view_boundary` tests passed (PID 129004). Check-only
  negatives matched `E_VIEW_ASYNC` at the precise source token in four
  unused signatures and seven body cases, including contextual conversion,
  erasure, an immediate subview, and an unreachable branch. A same-named
  scalar method and synchronous raw helper remained checkable. The healthy
  sample also passed a buffered source VM run.
- The only selected test in `f2_imported_window` was
  `qualified_reader_shape_rejects_private_foreign_generic_and_indirect_names`
  (PID 24184, 1 passed, 3 filtered). It retained `E_READ_WINDOW` for the
  imported async reader and other rejected shapes. Rejected inputs were
  never executed. The shared initializer tests added three passes, for
  eight in total.
- `tests/async-view-boundary.test.wang` copied three bytes, read the
  second via a synchronous subview, and passed a scalar to the awaited
  increment. The sample asserted 69. Source, packaging, plugin-free
  native build, cold archive and PE PIDs were 80284, 115820, 26836, 81656
  and 35332 respectively. The source VM, fresh source-absent ABI 2 archive
  and default self-linked AMD64 PE returned 0 with exactly
  `async view boundary passed\n` (27 bytes). Only the cold archive emitted
  the expected single installation line on stderr.
- The two samples accounted for ten healthy commands. Both changes and
  `language-core` passed three strict checks total, not twice per change.
  All 18 shared Jobs had exit 0, both EOFs and natural zero active members.

This is a direct type and expression boundary. It does not prove
transitive containment, a general borrow checker, absence of aliases
inside opaque values, suspension liveness, scheduler or cancellation
semantics, other targets or the full async contract.

SHA-256:

~~~text
CLI              754846D662A2C68133A27E427F4B11E93B2C49C1F2F8109BCA3B6EE081A48FBD
async test       AFD5B9EEA5C0569B2D94AB97351ACB5E113AD4F096866D91023B675727E9810D
imported test    0D34516991635EA1840CCEACFB63D3B75E82B15286F6EDC54565F80659826F66
source           A94CDD670513F53671D58CB2561DC64FC71107ACA31FAD0ECDADEF3EB5889E78
archive          695C41C1DBBD59B3B7FFC8939001AECEBF93F26A1794BE2D2B34479F33F19A35
pack             71D70015B7B13F5F94FBA141CAEFE668C1A645C020F02583BA45B80D2B459016
PE               FB5AC79B4ED781FFDD06CD55A7B93D4CEF12BE5662FA66806BAF0E9F5BB967AD
each stdout      9328D95B89E2DACD72D224E3B482645C546CBB1B6A44974614E73FEC0E3AE72B
shared index     D6A04C1C430C16EF0E099A0350C3FD176B0D8DEE69FDAD2D7E4AFEAA3ADDBE47
~~~
