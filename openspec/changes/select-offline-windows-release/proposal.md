## Why

The installer can only acquire a new version through the online release API, even if the operator already has the verified files. A local source lets isolated Windows guests exercise the same staged install flow without GitHub, mirrors, or credentials.

## What Changes

Use an exact version directory and fixed native MSI name under an explicit local root. Validate a staged copy against the complete local checksum table before extraction. Prevent local input fallback, existing-version overwrite, or activation after validation or extraction failure.

## Impact

Windows PowerShell install source and its tracked site mirror only. Existing online acquisition and explicit local version selection remain distinct. No site deployment, new signing claim, or platform extension.
