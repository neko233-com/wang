## Decisions

The version field in an older archive is the producer version. Preserve it
as-is and add an optional package_version. New producers always emit the
source package version; readers display it when known and fall back for old
archives. Binary package manifests carry both package_version and
compiler_version. This metadata alone neither authenticates a package nor
grants compatibility or version-upgrade permission.
