## Source

- [x] Wire explicit CLI opt-in with default behavior unchanged.
- [x] Add argument, dispatch and tiny authored-source tests.

## Focused acceptance

- [x] Run only the two targeted private_symbol_build parser and dispatch tests on Foshan.
- [x] Exercise successful standalone console packaging in-process through the production helper; no generated EXE was launched. The original W161 check also recorded the former GUI refusal.
- [x] Exercise the current server/console and app/GUI mode mapping and incompatible flags in the focused CLI checks.
- [x] Link default and opt-in ordinary GUI builds in-process from one tiny sample. Compare actual GUI headers, entry and imports/exports, public COFF symbols and app pack identity, and verify the selected private label changes. Keep all artifacts within 8 MiB and do not launch either PE in the fixture.
- [x] Run both authored GUI outputs once in separate hidden native jobs and confirm exit 42, empty streams, zero active processes, and scoped scratch cleanup.
