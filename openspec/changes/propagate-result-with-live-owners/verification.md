# Planned verification

On Windows x64 MSVC, run exactly the three tests matching local_strong::result::tests:: with Cargo locked/offline and two build jobs. Verify the plan, check the unsupported shapes without executing them, and inspect actual native CLIF for one helper call plus one old-owner release and both return edges using the current strong slot and nested owner. Negative controls are static only.

Run only the healthy fixture in the default CLI: source run; pack it as one ABI2 module; self-link with plugins disabled; run the archive without loose source or shared caches; run the actual AMD64 PE. The healthy program checks the prior weak observer is expired and compares Ok and Err, with an assertion that can only run on Ok. All three print result live owner cleanup passed plus LF; expected stderr is empty except for the standard cold archive banner.

Use bounded, process-owned Windows Jobs and capture EOF on both streams and actual active member counts. Validate only propagate-result-with-live-owners and ownership-memory in strict OpenSpec mode. This plan is not evidence that the new tests or native fixture ran. It does not claim arbitrary nonlocal or Trap cleanup or general resource budgets.
