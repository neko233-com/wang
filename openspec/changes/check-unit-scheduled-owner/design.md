## Context

The same three-PC worker runs twice, with two owner contexts and two different slot-2 values. A callback selected by Task.Launch is an ordinary job. It is neither a synchronous driver nor a linked LaunchScoped or LaunchWith job. Only the child's launch is inherited from that running parent.

## Decisions

1. Reuse the lexical I32 range 0..4, direct terminal matches and single scalar writeback. Prove `!(i < 2) && i <= 3` as a checked short-circuit expression, including both independent references to the induction variable. Resolve both unguarded Task arms, enumerate the four values and require slots 2,2,1,1. Mark progress at indices 1 and 3 and require the final flag and sum equality to 4. Neither an equivalent bitmap nor a different source predicate grants this permission.
2. Check the entire root twice, from the executable graph and fresh lowering. Check lexical immutability separately. Require four independent blocked targets, a four-entry readiness channel and four acknowledgements. Bind the first call directly in main. Preserve ordered releases, cancellation and negative Join on the alternate, the pending primary probe, and joins on the observer and remaining three targets.
3. Require a fresh fifth gate, its own task and a fifth readiness acknowledgement. Only then permit an ordinary Task.Launch of the private parent with the three joined targets and that held task in slot 2. Compare the exact launch, function reference and all argument identities. The sole callback instruction is a bare direct start of the same worker, passing its four Task parameters in order. Exclude unrelated entries, scope protocols, forwarding through another owner and hidden references in dead code.
4. Retain the terminal ownership sequence: cancel parent, negative parent Join, negative held IsDone, release the held gate and successfully join it. No observation transfers the independent task into the child scope. Admission must bind the one-use callback authority to the live job, its cancellation state, the exact call and ordered actual handles. Neither a host call nor a stale certificate alone is sufficient.
5. Carry only one selected target per epoch. A cancellation that wins while parked removes that wait and prevents the next score and suffix effects. It must not send a fabricated terminal value or cancel the selected external task. Closed or rejected admission cannot publish a partially authorized frame.

## Rollback

Roll back both the private compiler and matching runtime together. Retain the original Join-based source as a disabled-dialect control. Do not recover a missing callback proof from an archive descriptor or by calling the worker synchronously.
