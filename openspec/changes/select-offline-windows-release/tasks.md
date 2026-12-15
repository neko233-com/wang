## 1. Local offline source

- [x] 1.1 Resolve an explicit local numeric version to native fixed-name MSI and complete SHA256SUMS.
- [x] 1.2 Share the digest and MSI extraction path, stage before activation and prevent version overwrite.
- [x] 1.3 Add isolated AST/metadata/byte and publication controls with no Windows Installer or payload invocation.

## 2. Evidence

- [ ] 2.1 Run the focused offline source and default online checksum seam tests and scoped OpenSpec validation.
- [ ] 2.2 Verify actual default MSI extraction, installation/PATH, upgrade, rollback and uninstall only in an authorized isolated guest.
