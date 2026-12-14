## Context

The scope owns a single child. The three captured tasks are independent root jobs. A transport can carry a task without conveying permission to run or cancel its job. The two channel phases require different dynamic identities despite sharing storage, payload type and capacity.

## Decisions

1. Reprove the lexical root on cold load. Each of 100 rounds creates private ready and effect channels of capacity three, three independent gates, fire and a single Task transport of capacity one. Only the selected gate alias can be reassigned. Require three gated jobs, their three readiness receipts and the even/odd route. Only a literal print may interleave root steps.
2. Root seeds the right handle. The authorized parent takes that handle once, directly starts the four-capture worker under its live scope, publishes the new observer and only then sends acknowledgement 10. Root must receive 10 before it can take the observer. Neither a channel occupancy test nor an expression ID proves runtime ownership across rounds.
3. The lexical graph binds capture slots 0,1,2,0 to PCs 1,2,3,4. Authenticate the checked Ready-only projection, effect 1, then the direct bool selector at ordinal 3. Only this bool survives the first edge. PC2 and PC3 use one checked synchronous guard helper with distinct signed markers. The common final step consumes a new delivery on slot 0, then emits 3. Never infer this profile from targets 0x70024 or edges 0x80806: the retained standalone selection shares both words.
4. Race the authorized trigger with scope cancellation. The parent cannot be successful if its child failed or was cancelled. After both joins the remaining effect sequence must be empty, the selected signed marker, or that marker followed by 3. A successful child requires both effects. The losing gate must remain independently parked until its own explicit release.
5. Missing real admission or delivery must wake the applicable private waiters, not fabricate success or erase a committed observer. A real capacity-rejection handle is still published and acknowledged, but the root must not block forever on an impossible first marker. Never use general channel close or cancellation of an unrelated target as recovery.

## Boundaries and rollback

The front end owns selection proof, root protocol, guards and source checks. The VM and native backends own fresh per-invocation permits, delivery and safe failure handling. The joint verifier owns the cold and PE comparisons. This scope does not authorize concurrent use with other root protocols or establish combined scope coverage. Revert the isolated compiler and matching runtime together. No archive schema migration or conditional channel API is needed.
