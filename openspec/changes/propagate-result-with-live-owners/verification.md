# Planned verification

On Windows x64 MSVC, run exactly the three tests matching local_strong::result::tests:: with Cargo locked/offline and two build jobs. Verify the plan, check the unsupported shapes without executing them, and inspect actual native CLIF for one helper call plus one old-owner release and both return edges using the current strong slot and nested owner. Negative controls are static only.

Run only the healthy fixture in the default CLI: source run; pack it as one ABI2 module; self-link with plugins disabled; run the archive without loose source or shared caches; run the actual AMD64 PE. The healthy program checks the prior weak observer is expired and compares Ok and Err, with an assertion that can only run on Ok. All three print result live owner cleanup passed plus LF; expected stderr is empty except for the standard cold archive banner.

Use bounded, process-owned Windows Jobs and capture EOF on both streams and actual active member counts. Validate only propagate-result-with-live-owners and ownership-memory in strict OpenSpec mode. This plan is not evidence that the new tests or native fixture ran. It does not claim arbitrary nonlocal or Trap cleanup or general resource budgets.

## Windows x64 results

The first exact compiler candidate was 8795000c2afc54a2597fbbc6e768b6955b0b8bae (tree a7308936a374ac45bb185d936d43cfbf43cb90d9). Two scoped checks passed; the CLIF test failed when it compared raw SSA identifiers across blocks. Its original executable, dependency file, job and streams were preserved under index BCD19DD00352CBF3262B97DD5C8828D8208F4F735E468C31D70F34F24C446802. Cargo exited 101; both streams reached EOF and the Job reached zero naturally.

The test-only child 9dd2acb0da4306c92c4dac488fbdfcdd600dce7d (tree 9b08d2a78108b4ac78ed7f42946b05d6b06b45c7) kept production and fixture bytes unchanged. Its CLIF oracle resolves aliases and follows actual reachable predecessor arguments with dominance and nonempty agreement. It verifies a retain before the single old release, a single helper call, and the two concrete return paths each releasing the nested owner, current acquired clone and peer, in that order. The single scoped offline rerun passed 3/3, with 102 filtered out; unsupported forms were checked but not executed. The executable was A1184872038E890A00F8B785A2262F7C7344B3983289B4A861C5117B2C4959E0 (SHA-256); dependency file 6F2E8C33AE539831FED6924BBBDDD43412CBF471646EE02953D2467184746242; index EDE706D2CE0251CD821A430BE69E559C939DCB89844E7A49F5D162EB28FAE744. PID 75632 exited zero and reached stream EOF and Job zero naturally.

The shared default Windows CLI was built from ed18e3efb5fd879f57ff1e16b6cdf64f8fd6d553 (tree 3fe635a43b26770263f7d528f688492c5fc38ff8). Its frozen executable hash was 38D10A5F3D295BADE461B88549360320CB3E0514C9C9709E9749CBECCED7F0CC and fresh aggregate dependency hash was 8B1DCBFCF1E0B9F03C0A261C6624FF06AD86277F021EA183E7DA610D4B6272F1. The shared producer receipt was 2B6E6DCD66E812FE754E1504A080DADD75862310D6C052678B16E91BADEFD866; the original four embedded objects and Types marker were retained, not rebuilt by this consumer.

All five healthy steps passed on the same fixture (SHA-256 998E813DE8BAA9E10E74B9F9A336F0FBFB47A1ED5B933A58CD1E43F36252BAFD): source VM, pack, native link without plugins, cold archive VM and execution of the resulting AMD64 PE. The cold directory contained only the byte-identical single-module ABI2 archive with zero links. All three executions returned zero and printed exactly 33 bytes: result live owner cleanup passed plus LF, SHA-256 EC0B5A119B3A8C81C476CEB49516ECEC8AC80A082B8C7DAD8541065DA3F5581B. Stderr was empty apart from the standard cold installed-archive banner. The fixture distinguishes Ok 11000000000 and Err -23 and observes the replaced owner's weak count go to zero.

| Consumer artifact | SHA-256 |
| --- | --- |
| ABI2 archive (also isolated cold copy) | 8D78B5427461BB66E76C9972C1F4F7FEA1817F2E9F325BB9FAD4685238D47F61 |
| Linked AMD64 PE | 4CEF211EF856E5FD41290E63BFCA742269A1C464E195AFB60EC691A98ED75AB6 |
| Native package manifest | B16061A89157C444CE67A1B621050C2448C9B7BDD8DB7157383401D0C0789423 |
| Healthy consumer index | 4017B2788F6701C8B556C8B1BD9A537976FCE3F973B3D3E6119798057A89BD52 |
| Final strict index | 5B3F3D91553BB2933778E6FBADDAE3A8CF822601058F2B38EB635C271D3154D1 |

The first strict check exited 1 for a requirement-text length warning (job metadata 2F57B5BBF28DF02423FF597DE9BE60D5A092D73216D001748086924487D04EB7, stderr 4C172759390C1E21BC21E0229CE561B2E33D33B3198636DF41CEA02A96711B16); the second selector did not run at that point. The matching change and canonical requirements were shortened to 466 characters without changing the proof or executable. A strict-only follow-up passed both selectors. The healthy and strict Jobs were enrolled before execution and naturally reached zero after both streams reached EOF, without forced cleanup. Packing, cold execution and PE execution each briefly showed one member at root exit; the other consumers did not.

This verifies only the healthy synchronous checked slice on default Windows x64, not arbitrary ownership transfer, Hosted behavior, asynchronous/fatal unwinding, whole-contract closure or memory-use limits.
