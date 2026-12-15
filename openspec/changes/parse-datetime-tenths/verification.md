# Windows verification: datetime tenths

Measured commit `3008db7e25acab94f192fcfd983ea64743c317ae`
(tree `6676b375ba270cb15ec6345311530368e96cc1d2`) includes all
11 paths from `b5ace19beb706469af0b8392a2594b4eaf22a941` unchanged.
The scoped [validation plan](validation.md) ran once on Foshan with the
shared default Windows compiler. Its aggregate dependency file names the
tested module; the executable contains its exact bytes and the four checked
runtime objects. This group did not rebuild the compiler or runtime.

## Observed results

- The [datetime test file](../../../crates/wang-core/stdlib/tests/datetime.test.wang)
  passed 18/18 in strict VM (0 skipped) and 18/18 in strict native
  (0 unsupported). The three added cases cover scaling, the following
  digit as a literal and the containing fractional interval before 1970.
- The [consumer](../../../tests/fixtures/datetime-tenths.wang) matched the
  independent integer reference on all three routes: source VM, cold
  ABI2 and directly executed Win64 PE. Each produced exactly 45 LF-terminated
  rows (225 bytes). All ten digits, 11 signed instants at three precisions
  and two literal contexts were checked. At -1 ms, the respective results
  were -100, -10 and -1; at the explicit +05:30 offset the final literal 7
  was left for the next token, yielding 900 ms.
- The ABI2 archive contained the exact entry and datetime source with a
  single import link. The staged entry was moved aside before the cold run.
  A fresh home and a separate directory containing only the archive were
  used; stderr contained only the normal two-module installation notice.
  The default no-plugin build reported `bin-aot` with a PE runtime. Its
  standalone AMD64 PE32+ image ran directly in a fresh working directory.
  Both source VM and PE had empty stderr.
- The formatter checked three isolated files without writing. Strict
  validation passed for `parse-datetime-tenths` and `stdlib-datetime`.
- Each of the ten bounded Windows Jobs enrolled its process before
  execution, captured both streams through EOF, returned exit 0 and
  reached zero active members naturally. No retries or forced stops.
  No malformed text or panic route was executed. These results do not
  extend the scope to other tokens, time zones, all epoch ranges or
  other platforms.

## SHA-256 evidence

| Item | Digest |
| --- | --- |
| Frozen CLI | `53F29A37181ED9C9230629B0EE6D13D5435330BA4CB5F2A44081963FCF5AF69D` |
| Aggregate dependency file | `27613F1568F22F0CB25BD472891994B7078A1759590F401E67AC8497FA77FAAA` |
| Producer artifact list | `52438666995891726C65227CE7E20B325A16D28E9A73C302E21213B14FC123DF` |
| Embedded datetime (28147 bytes at offset 26078187) | `6D7DC19CDC036473F13DED1863768BFAB6A268FC8D7DD3497E6A376A93C6CFD0` |
| Test file | `B1A9DDB8B0435BE88EDF8BB11E4596E3D452272D796ADD25108C39E1E3FD36DB` |
| Healthy consumer | `156407394BE0303D6429C27B44C7DC9BA65EC3B7A0E7356981A30511E58368C9` |
| Integer reference and each of the three outputs | `2626CCC0DB075C69F9FB643DC5E2DCA1240B443B779287CAA612D39C0818F4C0` |
| Two-module ABI2 archive (31038 bytes) | `6F547D52994E0DBDE029B0AD837EDBF469C5AD679859F59E09060822127E9B30` |
| AMD64 PE (83456 bytes) | `4C4C77711DD4289C21EAC0D7C18C8B2FE889EC82FE87539F0948D2B238FE620A` |
| Native pack report | `B23E242D058E73C0C7A5F85C233CFD179FD9D6FE3041586D1B7C2E0412FAF695` |
| Raw-stream Job helper | `F3F080339F96B379333F54314C2332E142090B4C9523EDAE0B1B0445F56D8C3F` |
| Consumer runner | `787118C5F57E3ED1C695AD288CD92641D77B4D28D044C81DD7A2F2401F6CF5F0` |
| Local receipt index (80 files) | `FEB83B78DF2DB7F358049ECF33D7628EEB9EF948BC1A331949D5DF3B8A79632F` |
