## 1. Reproduction and implementation

- [x] 1.1 Show an existing archive changed under a failed W19 library build with a read-locked report. Record exit status and hashes, without running the image or watcher.
- [x] 1.2 Serialize the mandatory report first and retain same-directory archive staging and a last rename for both ordinary library CLI routes.
- [x] 1.3 Bind rollback to the original Windows handle, reject ambiguous metadata destinations, and cover both existing and absent reports.
- [x] 1.4 Cap existing and intended reports at 16 MiB before backup allocation or report creation respectively.

## 2. Local acceptance

- [x] 2.1 Run the focused `library_pair_` cases in the CLI and core on Windows under a process deadline. Verify locked retry, failed rename, oversized old/new and linked report rejection, contention and the original error.
- [x] 2.2 Record the patched public CLI failure and successful retry with paired bytes and exit evidence. Do not run archives or start a watcher.
