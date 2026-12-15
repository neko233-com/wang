# Verification

This is compiler evidence for the unchanged private unsigned proof. It is not a claim of passing one aggregate run, executing any Wang fixture, or enabling new public behavior. The original unsigned candidate was not included in W74.

## Source and actual outcomes

| Exact tested source / tree | Process result | Scope and outcome |
| --- | --- | --- |
| `b25dbf04727f5581ad811c1784f203ca4d75d294` / `ec95a6674f71cbf2d3abce1a6c931d0235c5c190` | PID 95056, rc 101, 23,834 ms | **2/3**. Dual-width admission and six checked refusal variants passed. Structural test read a lazy runtime import before lowering and failed. |
| `aae157da4a8163f82fbfc4bd22e9988ea1e895b6` / `12270a95e75bb3d399e61b64224eacba894a732c` | PID 26696, rc 101, 7,741 ms | **0/1**. Retested only the structural case after moving two runtime import lookups. Real compilation reached the argument check; the test had required equal SSA numbering rather than tracing the incoming value. |
| `15e63f9a7c9a8ef048b3c0447d914e71b4ded3d1` / `e7ef24a73767a6533e9f40fe09ed56e2b79eb2af` | PID 128700, rc 0, 24,130 ms | **1/1**. The same exact structural case passed for both widths, with 133 filtered out. Actual ordered comparison operands resolve through reachable incoming block arguments to the correct cursor and immutable formal. The unsigned header, advance, poll, Result call, and owner cleanup checks remained in place. |

The two exact structural attempts did not replay the previously green tests or any signed case. Every Cargo job was enrolled before execution, recorded stdout and stderr EOF and naturally reached active count zero; none required forced cleanup. The original compiler diagnostics and outcomes are retained.

After the last inner job recorded rc 0 and one actual pass, the outer guard returned rc 1: the live public checkout moved from `25a42e3589034a605da45649423f1ba94573636b` to the independently published W74 `87d9b423f02ff71aaeaaf2506ba498dc53609fc5`. The guard stopped at the public-source recheck, not at the test. There is no standard success receipt. The original catch-path artifact index and raw streams were frozen unchanged. A later read-only check confirmed the private tested commit remained clean, found the actual Cargo executable and matching dependency targets, normalized the relative fixture dependency to the same private source, and checked the four unchanged stock objects. No replay or replacement receipt was created.

## SHA-256 evidence

| Evidence | Initial 2/3 | First structural 0/1 | Latest structural 1/1 |
| --- | --- | --- | --- |
| Script | `878F1B6A5E8F8DD5748241C13C264524C845BA42A22455AD063F9E15DE2E20A5` | `1D39F5B69B4BE8DA213A87E7919285FC9599ECAF955C6514EA25245FEECBC4BB` | `0FE680A88DC5D1744E16726ACCBB3AFA0E754092F85C412955EBAD60A49FA911` |
| Exact scope | `3EEBB8277A381C9058356A187783C686477C3468BB8B17A16B40E326818BE7D5` | `9E631E9935E8CC78776D5F3A82CE3514D912F3FC3FE06AAE1BCCB14DB9197A70` | `9E631E9935E8CC78776D5F3A82CE3514D912F3FC3FE06AAE1BCCB14DB9197A70` |
| Job | `9BA8C7372EA2BEFF901CC7888C6DAA9052B9E5DC4F37E9D62F951EA76C5488A8` | `C406A236723865BDE4611FD1B6FFB532054A3995303BC3E326EF43E12D73B704` | `81DEEA0BFC5AFAADDEEC8B08AEEB0EE230568D8A798A027406959E94F92CC462` |
| stdout | `A582B563980710051003F0AD47C4384C85E1264B291390D69E513AD931B3C6F4` | `7D0A001D5AF2D63775BBCD0B3122E9AB406C6284254988EF8EC4D83F6CB28207` | `9E8B6FADEADD9FE9CAD62050550C14C388258A99B2F390D5EC4129B064BFE33E` |
| stderr | `366BC5030D84DED3983BB85223CF478303A28462A2EF6DEF49E868DA1898B986` | `6C4907EADD27CF215F6C16248EC8A571205D045AE3D34CACC30A213CC48BE9CC` | `B153EAFB09B5D4B4FF719F8E7EF9763EFE41708847D5B1D83028FB3E4783EB8C` |
| Actual Rust test executable | `63CF9901737C811ADBAD27A2D24A9450B8E3E32B3F7C08C3F9242DE19A7434B2` | `DFD20A681A1E55A4F07CDAB91995706E9647257917B08E46E4189FD5ABD2C334` | `6B13D9C44147D4B8EE802A59F24747E91DB95668ACD2ABA26BE900BDF7835147` |
| Its actual dependency file | `F6CA87CD7269E5F21D4EB7C79471F56C0CEE80336D78BCB310204134E7319FBC` | `F6CA87CD7269E5F21D4EB7C79471F56C0CEE80336D78BCB310204134E7319FBC` | `DA941AA0E34A6C5E611DA6C9BCE1D2D841638FAD9D4BD419ECFE77D5A12388F9` |
| Frozen catch-path artifact index | `5AF778760E3F4309F9C75E8A03B90E5F9BFE7CFCC85CB5E2EA368ECEB5A1AC90` | `44494B221AB546C9664B10E4D4D034682D6E52EBD598BD1E0C0965F1A2663025` | `632873A93AD27C7DAC7C2F1B8E5B87A888B4F91E2C4BF02814D979DC387D430E` |

The unchanged healthy fixture is 2,423 LF bytes (SHA-256 `8DFFE60944BCF28B82789B72FBFF8B83A61457574C7253AB08128DC697F99096`). Its independently expected stdout is 32 bytes, `processed unsigned zone batches\n` (SHA-256 `853EBEECBBE7A9AD4FB7A91A137BB92F559464433CAFEFE5F82753585D78783D`). Source execution, source-free cold ABI2, a real Win64 executable and dedicated specification validation remain pending.

## W75 integrated verification

The shared source, truly source-free ABI 2 and self-linked Win64 PE returned exactly 32 bytes (SHA256 `853EBEECBBE7A9AD4FB7A91A137BB92F559464433CAFEFE5F82753585D78783D`), using the same stock CLI. The pack had one source and an empty required/link set. Five consumer Jobs ended naturally, exit 0, both streams closed and Active0; receipt `606CD5E8FD3542E2A612E78CC064E22485C376D0319F585DE14319BA247791A3`. The earlier CLIF attempts above remain recorded, including their failed assertions and the final post-test public-base hold. The targeted change and canonical specification passed strict. This does not admit unsigned nesting, arbitrary comparison edges, or dynamic bounds beyond the specified proof.
