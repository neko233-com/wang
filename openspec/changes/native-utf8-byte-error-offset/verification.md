# Windows UTF-8 conversion verification

- Detached source base: `df5649893271042602d0772c7598a1ff28f54102`. Verified original CLI
  SHA-256 `FD9AAE7D3422337C9FB1BB4549224C631EE07DD8E7AE90506576F6F6CDCE5B5D`;
  fixed offline MSVC x64 debug CLI SHA-256
  `8A4F119F0F8D9F24E12DDA9C4EAE54DA2A9B6B63C9FB37B4D9FD835D51A326D4`.
- Ordinary source literal `e + U+0301 + NUL + U+1F600 + x` has 5 Unicode scalars and
  9 UTF-8 bytes. With unmodified default `wang build-bin` flags (except the output
  directory), the VM and AMD64 PE produced byte-identical lengths, indices
  and hex snapshots before and after the fix. The fixed positive PE
  SHA-256 was `54E296C67A69BB3EF29A007C9E9D4CD83C3FADEA11EC5CAABE1EF4A6CCA5253A`.
- Slicing bytes 3..7 of that source literal gives `00f09f98`. Both backends
  exited 1 before and after; the old PE only printed `invalid UTF-8`, whereas the
  fixed PE and the VM report `bytes.as_string: invalid UTF-8 at byte 1`.
  Fixed negative PE SHA-256 `A8615E02C9330B0370A7801DA3CB5D6377F2B4CBCEC4E70FDA1B8AD9B41F38C2`.
- Reproduce with `cargo test --locked --offline -p wang-cli --test utf8_byte_offsets`
  (1 test passed). Its single native image exercises a valid NUL/combining/supplementary
  payload and non-aliasing byte/view conversions, then eight malformed forms via
  both buffers and nonzero-start subviews: 16 positive-position comparisons
  with the VM, all exit 1 without continuing execution.
- In the x64 developer environment, ran
  `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force`.
  The tracked freestanding base COFF was byte-identical
  (`F01C497AF6027899253AC664C805D5BC37711E78B4AD8582829806AEA629A6A4`);
  the regenerated runtime-types COFF containing this change is ignored
  (`DB1322462F7E2E80E0E6951DA2CA87450E22B7340899F2701CC7B1F9A82AABED`).
- Strict scoped delta and canonical bytes specs passed. No change to filesystem,
  lossy decoding, grapheme handling, or binary consumers; no other target verified.
