## Planned Windows proof

Use the same frozen default Windows CLI containing the changed yamlconfig
Wang source. In a fresh private source root copy only
`examples/order_report/yaml-separators.wang` and the unchanged
`examples/order_report/src/report.wang` at their existing relative locations.
Run the authored entry, pack it once, and otherwise test only the archive
without any source or preinstalled CLI home, and an actual self-linked Win64
AMD64 PE in a separate source-free directory. No filesystem or network
operations are called by the fixture. Do not execute the old parser or a
rejected grammar case. Check the archive's two authored and four transitive
Wang sources, five package links (entry to yamlconfig; report to bigint,
csvstream and decimal; decimal to bigint), and required package set of
`bigint,csvstream,decimal,yamlconfig`. Check actual outputs, exit status,
both stream EOFs and bounded natural cleanup. Only this change's strict
validation is planned.

Independently: 1999 cents times 3 is 5997; refund 420 cents leaves 5577.
The supplemental CRLF sequence has raw lines of 7, 15, 9 and 4 scalars,
plus six CR/LF scalars, totaling 41. Document budget 40 fails first.
Line budget 14 fails at line 2; line budget 15 preserves the nested
quoted hash, signed number text and final empty item. The standalone plain
dash followed by U+00A0 keeps that scalar. Expected UTF-8 is 11 LF lines,
87 bytes, SHA-256
`64CBBCFD72CFC20BEC7BD97825B2E9A0DE930FE74B641C63890B83DC2B85C038`.

```text
59.97
4.20
55.77
0001#茶
Keep #茶
+42
null
document_too_long
line_too_long
2
- kept
```

Source-only: neither the Wang program, compilation, nor OpenSpec strict has
been run.
