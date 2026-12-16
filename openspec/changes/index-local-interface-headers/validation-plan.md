# Windows acceptance: pending

The two focused Core selectors are `editor::tests::local_interface_headers_report_exact_utf16_type_occurrences` and `editor::tests::interface_headers_do_not_guess_qualified_types_in_same_named_locals`. They use the actual checker with exact sources and verify every reference, qualified refusal, and unchanged local rename. The negative project checks with its supplied external module; the editor must not consume that module.

## Public CLI probes

Use the actual CLI in a bounded process owner. Use the named committed `main.wang` as stdin only: normalize LF and CRLF to LF, replace LF by CRLF, prefix **one UTF-8 BOM**, and encode UTF-8. Both specimens have a retained astral scalar before all offsets. These commands do not read a project or modify a source file.

| Stdin fixture directory | CLI arguments | Exit | Exact stdout or stderr content |
| --- | --- | --- | --- |
| `tests/fixtures/editor-interface-local` | `editor --offset 182` | 0 | stdout `interface\tReader\t92\t182\t308\n` |
| same | `editor --offset 125` | 0 | stdout `interface\tTicket\t46\t125\t136\t174\t247\t258\n` |
| same | `editor --offset 115 --rename Renamed` | 1 | stdout empty; stderr `No resolved Wang symbol here\n` |
| same | `editor --offset 360 --rename total` | 0 | stdout `local\tamount\t336\t360\n` |
| `tests/fixtures/editor-interface-qualified` | `editor --offset 279` | 1 | stdout empty; stderr `No resolved Wang symbol here\n` |
| same | `editor --offset 211` | 1 | stdout empty; stderr `No resolved Wang symbol here\n` |

The success streams have empty stderr. Use independent current-source identity, and record real status, both streams and process retirement. No Cargo, CLI probes, or strict validation were performed when this recipe was authored.
