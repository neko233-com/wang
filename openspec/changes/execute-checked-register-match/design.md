## One checked match plan

Reuse the ordered MatchPlan already consumed by the structured VM and Cranelift. Its private register eligibility projection requires exact checked bool or concrete integer subject, constant patterns or wildcards only, Boolean guards, same exact supported scalar result type in all arms and a final unguarded wildcard. Linked guards/results must independently lower to existing private scalar operations; otherwise the whole function follows the existing structured route before execution.

In register lowering the subject gets one independent value register. Each constant comparison and then the guard can jump forward to the next arm. Only the winning path computes and copies its result to a shared register. The final wildcard writes that register too. All successors are forward within the original region. The existing verifier checks Bool guards, same input types, fan-in must-write initialization, and enclosing loop intervals; no new opcode or runtime dispatch is needed. A trap keeps its checked source span and is never replayed through structured execution.

Keep existing annotations, watch/cancellation policy, private code limits, unsupported aggregate/enum/string patterns and finite matching without wildcard unchanged.
