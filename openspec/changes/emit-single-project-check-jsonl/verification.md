# Windows single-project JSONL check evidence

Exact before source `010f0ff739ceb1599ed28f7f5f60942d6bc636bd`, verified Windows CLI
SHA-256 `2705C8DF4D569C62640B7D73A1363EE091837FC11E8793E4EA09BFA8BEE9D8F6`.
Candidate offline MSVC x64 debug CLI SHA-256
`53B3897B3DFB880EE517662C3F2ED00919C24A787E13B2913BCC32B9D7B6E917`.

- On ordinary CRLF Wang source containing a type mismatch after `"é🌱"`
  and errors in two imports, `wang check main.wang --error-format json`
  used to print four JSON objects followed by the non-JSON line
  `check failed`. Candidate: four newline-terminated objects and exit 1;
  all previous objects, their ordering and UTF-8 output bytes are
  unchanged. Two runs produced identical complete streams.
- The affected Unicode source diagnostic still has scalar columns 51..53.
  The separate `check --json` still reports the original UTF-8 byte span
  [100, 102) and its own canonical order. Its stdout and empty stderr
  were byte-identical before and after.
- A normal syntax error still generates exactly two original diagnostic
  rows and fails, without a footer. Missing source and selecting an
  undeclared profile each now generate one locationless JSON record instead
  of one plain line; the original error message and exit status stay intact.
- Matching old/new text check, script check, run compile-error, native
  build rejection and archive build rejection were compared on the same
  files. No runtime program or archive was emitted from the errors.
  No workspace, native/embedded ABI or runtime diagnostic format was changed.
- Reproduce the whole-stderr parse, scalar/byte-position checks, no-code
  success path and unchanged text response with
  `cargo test --locked --offline -p wang-cli --test f5_query_diagnostics`
  (3 passed; strict delta and canonical module-gating validation passed).
  No full or cross-platform run was made.
