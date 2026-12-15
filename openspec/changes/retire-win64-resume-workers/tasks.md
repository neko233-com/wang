## 1. Runtime and contract

- [x] 1.1 Track exact original handle, generation, thread ID and physical debt through frame handoff and repark on freestanding Win64.
- [x] 1.2 Bound dispatch polls and root tail drain; only release a matching claim after actual signal and successful close outside the graph lock.
- [x] 1.3 Preserve existing continuation results and cancellation; leave hosted and other targets unchanged.

## 2. Focused Windows verification

- [x] 2.1 Build the measured Win64 FS object and prove that the real offline stock CLI embeds its exact bytes.
- [x] 2.2 Run the bounded stock fixture `crates/wang-cli/tests/support/task_resume_worker_retire.wang` as a no-plugin stock self-link, then run the standalone default-Win64 PE in an independent empty working directory (2/2). Check two ordered continuations, cancellation without cancelling the pending dependency, and owner cleanup. This does not certify exact OS-handle retirement.
- [x] 2.3 Link and run the private native fixture `crates/wang-aot/tests/fixtures/private_resume_worker_retire_runtime.c` under the isolated Windows Job; prove original-handle retirement and same-frame repark debt without relying on stdout alone. Windows syscall-failure injection remains unverified.
- [x] 2.4 Validate the exact original change using `openspec validate --type change --strict retire-win64-resume-workers`. The original and its exact evidence-correction follow-up passed; no canonical spec sweep was run.

No stable full sweep or cross-platform test is part of this change.
