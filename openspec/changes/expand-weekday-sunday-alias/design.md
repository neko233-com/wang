## Context
PLAN E02, pure Wang calendar logic. The existing stdlib_datetime_cron consumer uses parse_at and next_after. The package header and docs already say 7 means Sunday, but parse_field passes the canonical weekday maximum 6 to add_segment.

## Goals / Non-Goals
Honor explicit 7 without changing the stored weekday domain, day-of-month OR rule, named endpoint values, search horizon, offset arithmetic, wildcard step origin, numeric singleton syntax, or parser error policy. Do not add wrapped ranges or locale/DST handling.

## Decisions
Keep 6 as the canonical maximum. Increase the admission ceiling to 7 only while handling an explicit weekday segment. Validate raw ascending bounds, then step, normalize selected values, and use the existing unique insertion. Thus 5-7/2 includes Sunday but not Saturday; 7-1 is not a wrapped interval. Limit the increment before addition by comparing the step with end minus current. Once admitted, endpoints are in 0..59, so subtraction cannot overflow. Each segment has at most 60 iterations, including both Sunday representations when present in an explicit range. No new collections.

## Risks / Trade-offs
Do not reinterpret SUN as a high endpoint; use 5-7 rather than FRI-SUN. A previously invalid expression containing explicit 7 can now schedule a real event; review configuration that relied on rejection. Roll back to the prior parser by spelling Sunday as 0 or SUN and expanding affected ranges manually. Recompile consumers to embed the fix; existing binary and source archives do not change in place.
