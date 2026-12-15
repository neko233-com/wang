## ADDED Requirements

### Requirement: Opt-in numeric access to binary32 rows

Directly importing `soa_float` MUST expose `get(row: int32) -> float32` and `set(row: int32, value: float32)` on `soa.Float32Column`, equivalent to `soa_float.read` and `soa_float.write` with the receiver first. They MUST apply Math binary32 bitcasts to the existing checked raw methods, not duplicate storage or use numeric casts. The package MUST NOT grant Math or make a raw `soa` import require it.

#### Scenario: Aliased column and ordered operands

- **WHEN** the receiver, row and value expressions mark successive calls before storing -12.5 in row 1 of a three-row column
- **THEN** each runs once in source order, an existing byte alias shows 00 00 48 c1 at offset 4, and the store leaves adjacent rows intact

#### Scenario: Numeric and raw bit patterns

- **WHEN** a caller transfers either zero sign, the smallest positive subnormal, positive infinity or raw NaN 0xffc12345 through numeric reads and writes
- **THEN** non-NaN bits round-trip, reading does not rewrite the source, and the numeric NaN store writes 0x7fc00000, not the original payload

#### Scenario: Raw-only policy and package alias

- **WHEN** a profile allows the two packages and their other dependencies but explicitly denies Math
- **THEN** raw access still checks successfully and importing `soa_float` even under an alias reports `E_MODULE_DENIED` for Math; permitting Math allows the same typed source
