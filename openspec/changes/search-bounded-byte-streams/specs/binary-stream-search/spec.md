## ADDED Requirements

### Requirement: Exact bounded byte stream matching

A matcher SHALL privately capture a nonempty pattern of at most 4,096 bytes. Accepted windows SHALL be searched in stream order without retaining input, and may return one exact overlapping match per call. Results SHALL report the first unconsumed caller index and a zero-based absolute stream start when found. Stable earlier partial prefixes SHALL be carried across windows.

#### Scenario: Marker crosses independently reused windows

- **WHEN** a marker starts in one window and ends in another
- **THEN** it SHALL be reported at its absolute start without retaining the earlier caller buffer

#### Scenario: Consecutive matches overlap

- **WHEN** the suffix of a match is also the beginning of the next match
- **THEN** resuming from the returned caller index SHALL preserve the overlapping result

### Requirement: Byte matcher budget and closure

The entire offered window SHALL fit the remaining cumulative byte limit before any bytes are consumed. Success SHALL charge only consumed bytes. An invalid window SHALL be retryable without progress; an oversized offer SHALL fail without progress and latch that error. Finishing SHALL consume nothing, be idempotent, and refuse further feeds.

#### Scenario: A large offer contains an early match

- **WHEN** the offered length exceeds the remaining budget but its first bytes would match
- **THEN** the matcher SHALL return no match and retain its prior stream position

#### Scenario: Final input ends at a partial prefix

- **WHEN** a caller finishes after a short unmatched prefix
- **THEN** finishing SHALL succeed and emit no synthetic match
