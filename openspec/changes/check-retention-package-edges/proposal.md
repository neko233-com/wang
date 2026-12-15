## Why

The Wang reader for build manifests validates module import IDs, but still
reprints a package edge whose tuple is malformed or contradicts those IDs.
An inspection tool must not present such data as accepted graph evidence.

## What changes

Validate the existing package edges before returning a module report. Keep
manifest format, row and edge order, legitimate repeated package imports,
legacy function-only reports, and the tool's filesystem permissions.
