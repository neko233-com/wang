# Optional parser condition checks · Windows x64

Measured source `c3c526da66b4fbd1c8bc889b9517ef6be9b31b38`, tree `6a693209c0c1b517ae6d93a106304388ba70b4e4`, directly after `a9291689f51d8633a65e311bc1ef8e5bea9cd266`. Rust remains the sole production compiler.

## Syntax-only control

```
cargo test --locked --offline -j2 -p wang-core --test subset_conditions --message-format=json-render-diagnostics -- --test-threads=1
```

3 passed, 0 failed, ignored or filtered. The VM loaded the optional parser and lexer, **not** programs built from the supplied strings.

- The accepted AST preserved postfix order through nested grouping, recursive `else if`, `while` and an unchanged `for i in 0..1` range.
- The subset parser rejected seven headers: three bare conditions, three conditions with operators outside the closing delimiter and one missing closing delimiter. Each first mismatch used the parser's own expected token, index and found token, not the Rust diagnostic code.
- The production editor index resolved the four references/declaration offsets in a healthy source. Its parser and the formatter syntax validator rejected all seven malformed headers. This is not external editor, full formatter, bootstrap or self-host coverage.

PID 93044; no competing Cargo root at either preflight. The compiler artifact and matching dep-info were selected from the actual Cargo result. SHA-256:

| Input or result | Digest |
|---|---|
| `selfhost/parser.wang` | `262F73ADA811E8E9ECBA6E465841A8F225EFAF6007709FCA7C42724342D7927C` |
| `crates/wang-core/tests/subset_conditions.rs` | `D9BBE537A0CF1CF0D5834BB80D7305635D447BB249C370C3E032A06BB89F1D07` |
| Test executable | `4AFA701BA501CCDE76BC1DC2822EA973ABB08656A863423379F7B3A5EF1F554D` |
| Test dep-info | `AF6BBDDE5C4A2B5C07C60A31B254987FA66BF994DD158B124F591C8992DC70EA` |
| Cargo stdout | `2B8BC26CEB01348D07F134ED0B63350BC0BABDC7272B96DBFCDAC2E137B55029` |
| Cargo stderr | `B0803E6D398BC501EAE821943544F983F38319CA62CDE17EAA45297D6A5E17C7` |
| `subset-conditions-c3c526da/sha256.txt` | `166EB47565FF06C5493D76033E8E2565410E3CF819CCE2DA66EF79284F86AE3A` |

## OpenSpec

| Strict selector | PID | SHA-256 of successful stdout |
|---|---:|---|
| `validate align-subset-condition-parens --strict` | 72968 | `13E3B5EFDF4535473E78F9E232B477FAE005BD33E6EB6969710DE9DE1AA83C42` |
| `validate selfhost-subset --type spec --strict` | 91028 | `EBFF42306A9F5450066BAA2CE1370314934A9185076A0866038FABDFEB3EBB4F` |

Both stderr streams were empty. The Job helper set its own log directory during import. The 13 new strict records were copied byte-for-byte against the original hashes to a dedicated index, without rerunning validation. SHA-256 of `subset-conditions-strict-c3c526da/sha256.txt`: `90B379AAF4A898BCE76D9B989428F12256B2DBD89213D5353A287CEA30354D3F`.

All three processes used pre-resume Job enrollment, bounded waits (360 s for Cargo, 20 s per selector), actual exit 0, both stream EOFs and natural ActiveProcesses = 0. No other suite was run for this change.
