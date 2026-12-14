## Checked source edge

Base: the isolated B3 toolchain at `48e72133846579dd637a6a89f5e8635cc976356b`. The sole migrated input is `crates/wang-core/tests/support/typed_unit_scope_race.wang.txt`. Review the original `resumable_task_scope_race.wang` alongside the migration audit.

1. In the root body of main or its direct range body, the transport is an immutable fresh `Channel<Task>` created with literal capacity 1. Its only two uses in the region are as a parent argument and as the receiver of the immediately following immutable Receive. Scan nested and unreachable expressions too. Reject aliasing, closing, additional producers/consumers, intervening actions or reuse from an outer iteration.
2. Main binds one `Task.LaunchScoped` with the sole resolved function reference to the private synchronous parent. Reject other parent or main authority: host invocation, indirect/direct calls, another reference, token, ordinary, detached or fallible launch. Keep synchronous main-owned drivers separate.
3. The parent has one expression: a Send whose sole argument is a direct captured Unit start. Bind its three independent roles to the actual parameter slots: a previously launched external Task, the exclusive transport, and the effects channel. Their positions can vary; neither names nor file paths confer permission. The worker still uses the existing one-PC Task + Channel<int> certificate, zero spills and existing terminal cases.
4. Preserve an immutable in-memory proof of launch and worker-ref IDs, role permutation and arguments, transport creation, correlated Receive, Send receiver, direct start and original captures. Rebuild it on cold load. Verify the complete edge before enqueueing, and the matching local IDs before dispatch and publication. A forged builtin, mismatched target or changed argument cannot fall back to another launch path.

## Admission, execution and publication

The checked edge is not itself a runtime token. The VM must transfer one private permission with the real scoped job, not a public call-by-name flag. Win64 must bind the scoped thunk privately and verify live task context rather than assuming TLS installation succeeded. Evaluate the Send receiver first, then the child arguments once, then register the child under the current parent. Keep ordinary Send and ordinary Receive paths unchanged. The exclusive open slot means this particular publication has space; no broad nonblocking property is claimed.

| Stage | Required behavior |
|---|---|
| Parent allocation/submission refused | No legitimate publisher exists. Reject the caller before it enters an unbounded Receive. Release task/context/ticket resources once. |
| Parent admitted, permission or TLS missing; child creation or publication fails before commit | Never run the child as an unscoped root, manufacture a success or deliver a null Task. Fail the private handoff and unblock the certified receiver with an explicit error. Unwind any acquired ownership, without republishing or abandoning a registered child. |
| Child successfully registered but capacity refuses its continuation | The resulting non-null failed Task remains a **real** observer. Publish it exactly once. Preserve its failed outcome and propagate failure through the parent after drain. This is not parent submission failure. |
| Observer already committed | Sending the handle neither detaches the child nor transfers parent ownership. Cancellation, completion and failure continue to use the existing scoped tree. A later error or cancellation cannot withdraw the committed notification or send twice. |

The external target is a prior ordinary task, not a child of this parent. Cancelling the scope must not cancel that target. Parent body return is not completion until its child has drained. A cycle must be refused, never mapped to Ready, Cancelled or Failed as a delivered await result.

## Rollback

Keep the original control and prior sealed compiler, runtime object and compatible packages together. Stop new launches, release controlled gates and drain before rollback. Do not transfer live parent permissions, mutate an installed archive or rewrite its capability marker.
