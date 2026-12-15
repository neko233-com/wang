## Implementation

- [ ] Combine nominal type and exact checked launch/await descriptor with explicit consumer refusals; leave legacy task/status and async erase guards intact.
- [ ] Wire real owned VM root scheduling and typed terminal observation, with status/result consistency, use of the held observer, and deterministic scope drain.
- [ ] Verify positive typed root and negative consumers before any permit is accepted. Add a targeted suite only after code is integrated; no stage below represents execution evidence.
- [ ] Verify direct runtime min/max, single evaluation, independent work, queue refusal, cancellation/failure, no result leakage, and exact owned retirement.
- [ ] Keep isolated ABI 2 cold and real Win64 PE as separate follow-up milestones. Do not enable either from a checker-only or VM-only signoff.
