## Route order

The PowerShell release selection first resolves the expected digest from
the selected release's own SHA256SUMS. Absent or unavailable metadata,
read failure, missing or malformed selected row, and inconsistent
strings for a duplicate row fail closed. Repeated identical hashes are
unambiguous. Existing source mirror and download behavior stay in sync.

The gate precedes the cached-version short path, version switching and
PATH changes. Reselecting already installed bytes does not reverify
them. If a download is needed, verify the actual package digest before
MSI or ZIP extraction. `-Use` remains the explicit local-only way to
select an already installed version during an outage. No signature,
publisher trust, or general install transaction policy changes.

## Verification plan

Use the checked-in PowerShell test with a newly created private directory
in a bounded Windows Job. It parses the actual script, checks the edges
for local/remote/cached selection and extraction, and executes only its
two selected checksum functions with a local data-only download stub.
No installer entrypoint, network, PATH/junction changes, MSI executable,
or extraction. Include missing table and URL, download and read
failures, missing/malformed/conflicting rows, repeat identical rows and
actual matching and wrong fixture bytes.

```powershell
pwsh -NoProfile -File tests/install-release-checksums.ps1 -ScratchRoot <private-folder>
openspec validate require-windows-release-checksums --strict
openspec validate distribution --type spec --strict
```

This scope cannot close PLAN's real Windows install, upgrade, rollback
and uninstall gate. Those still require a separately authorized isolated
installation and an actual fresh shell with its first resolved executable,
hash and version. No website deploy, release asset rewrite, published
installer change, POSIX test or cross-platform result.
