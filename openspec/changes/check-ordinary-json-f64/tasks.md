## Source

- [x] Add the checked native scalar wrapper for ordinary JSON f64 conversion.
- [x] Share float lexical/verified arithmetic decisions without changing the legacy fallback.
- [x] Author the tiny positive, negative and explicit partial-domain fixture.

## Windows evidence

- [ ] Independently measure the new Types object, checked symbol and unchanged runtime roles.
- [ ] Run the exact `--test json_checked_f64` VM unit and the three ordinary Windows routes in [the fixture plan](../../../tests/fixtures/checked-json-f64.md).
- [ ] Validate this change and `stdlib-serialization` with strict OpenSpec.
- [ ] Track general native decimal rounding separately; do not close B02 from this slice.
