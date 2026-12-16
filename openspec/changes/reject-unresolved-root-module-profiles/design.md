## Decision

Use the existing `Project::validate_profile` once at the common filesystem loader boundary. This is applied only to the application root being loaded, before workspace canonicalization or any config/source/cache work in that loader. Dependency manifests still apply their ordinary selected-profile/base-policy rules. Manifest discovery necessarily precedes profile validation; caller-supplied script text can already have been parsed, but does not cause a source graph or artifact to be loaded.

The path-based watcher already returns profile problems as setup errors after observed manifest discovery. The direct-project path enters the common loader and gains a stable checked diagnostic. A profile removal is rejected without visiting stale parsed inputs or reusing a previous checked graph.
