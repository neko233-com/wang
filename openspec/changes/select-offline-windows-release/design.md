## Decisions

- Offline source supplies the installer-generated asset descriptors from one version directory, never executable metadata or paths found in the checksum table. Table and payload copies are bounded and the table is read completely.
- The ordinary checksum comparison and MSI extraction path are shared. Offline requires the fixed CLI/host layout and publishes a fresh staged version before invoking normal activation. Installed versions remain unchanged and can be explicitly selected with the existing `-Use`.
- Operators supply trusted local release input without concurrent mutation. Checksums identify bytes but do not authenticate the release. The transaction boundary here is validation/extraction before activation, not OS-wide rollback of junction and PATH operations.
