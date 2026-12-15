## Decision

Let `q = floor(epoch_ms / 60000)` and let `o` be an int32 fixed minute offset.
The local minute is `q + o`: adding an integral number of minutes commutes
with floor. Existing quotient and remainder helpers implement floor for
positive divisors, including negative times, without negating INT64_MIN.
Divide the local minute by 1440 for the civil day. Its nonnegative residue
supplies the hour and minute. Calendar conversion and day selection are unchanged.

## Search invariant

1. The first UTC candidate is `q + 1`, never the containing minute. Its range
   is -153722867280912 through 153722867280913. A terminal input may produce
   the latter minute *number*, but it must never be turned into milliseconds.
2. Compare with both the original inclusive first-candidate + 2635200-minute
   horizon and 153722867280912 (floor of INT64_MAX / 60000). A candidate
   beyond either bound goes to the unchanged no-match panic.
3. For a candidate inside the loop, the local minute magnitude stays below
   154 trillion even at int32 offset limits. The corresponding civil day
   magnitude is under 107 billion. A day or month skip reconstructs UTC as
   local day × 1440 minus the offset, at most 31 days ahead. Rounding the
   hour up advances by 1..60; a failed minute advances by one. Each step is
   strictly forward. The same guards apply again before the next match.
4. Only a match reaches the final multiplication by 60000. Its result lies
   between -9223372036854720000 and 9223372036854720000 inclusive. Clamping
   a missed candidate to the last instant would violate strictness and is
   deliberately not used.

## Scope

A fixed offset is not a timezone transition rule. No new `matches_date`
range, date parsing, Gregorian conversion, named zone, allocation, performance
or whole-program determinism contract is inferred. No out-of-domain execution
is needed to see that a candidate already above the representable bound never
enters the loop.
