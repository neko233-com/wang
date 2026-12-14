## 1. Implementation and deterministic coverage

- [x] 1.1 Prefer recorded source digests over the poll when an attempted reload fails.
- [x] 1.2 Record parsed path dependency TOML on loader success and refresh polling evidence on checked hits, without widening semantic reuse or loader-failure observation.
- [x] 1.3 Add in-process controls for restored source edits, changed manifest entries, comment-only updates and excluded external loader failures.

## 2. Windows acceptance

- [ ] 2.1 Run the isolated `source_watch_consumed_` group in `wang-core`'s `parse_cache` integration test under the process deadline. Record exact outcomes and owner exit evidence. Do not start a watcher or run an archive.
