## 1. Read-only ingress

- [x] 1.1 Implement strict wide argument tokenization and separate bare and Sys error handling.
- [x] 1.2 Implement bounded display-only cwd reads preserving the native success and error envelope.
- [x] 1.3 Add focused source, ABI2 archive, default PE and malformed argument controls.

## 2. Windows acceptance pending integration

- [ ] 2.1 Rebuild and compare the single Windows types COFF; re-embed it into a fresh matching CLI.
- [ ] 2.2 Run the valid vectors and PE import guard under a before-execution job; record actual results for source, source-absent cold archive and native product.
- [ ] 2.3 Check both lone halves independently on the verified new native product, verifying the Sys IoError and bare failure paths; confirm every owned process is reaped.
- [ ] 2.4 Record the limits of coverage for process-wide directory races, unusable directory names and unusual raw command lines.
