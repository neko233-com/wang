## Decisions

- Normal builds and explicit preflight callers use the same gate. The read-only option returns before Cargo metadata, WiX resolution, output-directory creation and execution.
- A bounded, fixed-field parser uses the same stream as SHA-256. It checks the selected machine and image roles, not the complete PE loader, signature or package contents.
- The path-free receipt describes inputs as observed. The caller must use a local candidate directory whose files are not concurrently rewritten; the receipt is not a transaction across inputs or a signature.
