# Windows selected import location evidence

- Exact baseline source `d0ec00f1a7c83767cdc24d82a7acac07b03cdf5b`, rebuilt offline
  in this detached lane for Windows x64. CLI SHA-256
  `3E41C3F88B6EDE688289FC0CF998C54B18BEA6F5B3E24AEC2A693269C724449A`.
  Fixed CLI SHA-256
  `819F202FDE73A117DE2104963FB5A47FF899E087207B940550EBFA105E546AD7`.
- In an ordinary two-file fixture, `main.wang` imports readable `helper.wang`.
  Line 2 of the helper is `/* é🌱 */ import "libray.wang" as missing;`.
  Before: `wang check main.wang --json` exits 1 with all location fields
  null. After: the same message and exit status, file `helper.wang`,
  scalar line 2/column 10, and original half-open UTF-8 bytes `[34,66)`
  selecting the full import. The document remains `wang-check/1`.
- An ordinary local package declaration with a missing selected entry produced
  the same message and status as before but now points to the selecting
  `import local_lib as helper;` in the app at bytes `[0,27)`.
  Missing root entry, diagnostics in readable imported source, healthy
  check counts and `wang-symbols/1` documents compare unchanged.
- `cargo test --locked --offline -p wang-cli --test f5_query_diagnostics`
  passed all 4 cases, including unopenable and unreadable selected files,
  agreement between existing JSON/JSONL location fields, and unchanged
  public/private import behavior. Both scoped OpenSpec validations passed.
  No archive, runtime, ABI, cross-target or full-suite validation was needed.
