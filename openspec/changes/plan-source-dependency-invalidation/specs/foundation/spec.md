## ADDED Requirements

### Requirement: Checked source dependency impact

SourceWatch MAY capture a bounded dependency snapshot from the same
successful checked path build. It MUST bind complete source bytes, module
owners, resolved alias/import edges and the consumed config/lock scope,
without independently reopening paths. Missing required identity or exceeded
metadata bounds MUST return no snapshot and require broad invalidation.

#### Scenario: A changed import closure

- GIVEN two admitted snapshots under the same authority and ordinal mapping
- WHEN source files or bindings change
- THEN report the changed or added modules, removed modules, and surviving
  dependents across the union of old and new reverse edges, in stable order

#### Scenario: Complete graph required

- GIVEN the observed lock/policy/owner scope or shared ordinal identity changes
- WHEN comparing the snapshots
- THEN every current module is affected
- AND the report MUST NOT authorize a reusable native or checked artifact
