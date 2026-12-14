## Why
A documented Sunday spelling cannot schedule a game event. The weekday parser rejects 7 as out of bounds before normalization. A separate arithmetic defect increments even after the last selected value, which can overflow for a valid positive int64 step.

## What Changes
- Accept explicit 7 only as a weekday endpoint, applying steps before normalizing and de-duplicating.
- Bound the final increment in the shared segment loop.
- Add focused consumer, calendar and rejection checks. No new package, API, timezone or scheduler.

## Capabilities
### New Capabilities
- `stdlib-cron`: capture the Sunday alias and bounded step rules for the existing package.

### Modified Capabilities
None.

## Impact
Own only cron.wang, its hand-written cron.test.wang, docs/cron.md, the stdlib-cron spec and this change. No layout, compiler, permission or external dependency changes. Existing valid schedules retain their original semantics; previously rejected Sunday spellings start working.
