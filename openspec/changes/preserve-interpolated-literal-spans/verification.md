# Windows x64: nested literal fidelity

## Reproduce the value change

Use a new scratch directory, a UTF-8 file without a BOM, and actual CRLF bytes. This PowerShell construction makes spaces and line endings reproducible even in a checkout that normalizes line endings.

```powershell
$crlf=[string][char]13+[char]10
$sample='fn main() {'+$crlf+'Io.Println("{r#"甲  '+$crlf+'  乙"#}");'+$crlf+'}'+$crlf
[IO.File]::WriteAllText((Join-Path $PWD 'nested.wang'), $sample, [Text.UTF8Encoding]::new($false))
```

Input SHA-256: `0DC9EEE269EB0561A603A298B049EA204E235EC70E679547F6C04EE1E66ABB5A`. Run `wang run nested.wang`, `wang format nested.wang`, then `wang run nested.wang` again. Capture raw stdout without text conversion.

- Baseline `98d419f3d678a7f7a28db9190d688d240457895a`, CLI SHA-256 `B9A9F8967A1C8B661E52CC84E943E855B2CAA41D3FA162359636F2840603AE17`: all three commands exited 0. Stdout changed from `E794B220200D0A2020E4B9990A` to `E794B20D0A20202020E4B9990A` (hex). Parsing alone missed the movement of two spaces across the CRLF.
- Integrated `a654bbe340651920466da83fe989ff5a3161c036`, CLI SHA-256 `B67EC164001A1A44257377CE351A2D690C650DCF9B3F8838F8155FB9958720E6`: start with the original bytes. Before the first write, `wang format nested.wang --check` exited 1 and left the input unchanged. The first pass added four spaces before `Io.Println`; the second changed nothing. File SHA-256 after either pass: `8932F14E4335C5BBC82CF13BEEDA87499FC44DBFDE39ECB19566DAA19058CAEE`. The final check exited 0. Output before formatting and after each pass was the original 13 bytes, SHA-256 `6E8A8CBB9B2AAE0D7F9CB4BA34293C561F3F2FD95FDD889FB6D30BA60C2236FA`.
- A separate input truncated after `乙` had an unterminated interpolation. Formatting exited 1 with the existing syntax refusal; disk SHA-256 remained `F16B77908E9E04748FD17E5E04625B55F41652599DF76863F504DC9EFF3C40B9`.

## Focused gate

- `cargo test --locked --offline -j 2 -p wang-core --test format_matrix` passed 280/280. The matrix covers LF/CRLF, raw delimiters, nested quotes, escaped braces, multiline byte literals, comments, script/BOM handling, real braces after a closing token, malformed editor buffers and second-pass stability. VM checks compare original output with both rewrites for ordinary and raw interpolated strings.
- One `cargo build --locked --offline -j 2 -p wang-cli` produced the integrated CLI above. Both commands used default features, dev/test debug level 0, no experimental environment switches or compiler override, and the four unchanged Windows runtime objects from the baseline.
- On Foshan, the two Cargo commands (120 s deadlines), eight integrated formatter/run invocations (15 or 30 s) and [seven UTF-8 integration commands](../decode-strict-utf8-windows/verification.md) shared one 17-job receipt. Each ran in its own bounded Windows Job, was waited, and had zero active processes before disposal. Only the two expected refusals above exited 1. Three baseline jobs were separate.
- No lexer or parser change, external editor package acceptance, full regression, other platform or Actions run.
