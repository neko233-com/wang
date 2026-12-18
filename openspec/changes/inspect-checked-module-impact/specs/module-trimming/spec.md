## ADDED Requirements

### Requirement: Checked-source module change impact

The pure Wang retention tool MUST provide an explicit `--affected mN` query over the checked module table of a native `wang-pack/1` manifest with a `wang-retention/1` report.
The query MUST emit a `wang-retention-impact/1` JSON object with the changed module at hop zero and all reverse-transitive importers at their minimum hop distance.

#### Scenario: Sparse module IDs and cyclic imports
- **GIVEN** a checked graph containing a diamond, a cycle, duplicate basenames, and an excluded module
- **WHEN** the consumer requests impact for the excluded module's exact ID
- **THEN** the result names the module and each importer once in shortest-hop numeric order, without including disconnected modules

#### Scenario: A malformed row outside the selected closure
- **GIVEN** a valid query ID but an invalid direct import in a disconnected module
- **WHEN** the graph is analyzed
- **THEN** the query fails without producing an impact report, even though the bad row would not be reported

#### Scenario: Remaining stated constraints

- **WHEN** this requirement is exercised
- **THEN** The rows MUST be ordered by distance and then numeric module ID, independent of row or edge input order.
- **AND** Excluded modules remain graph nodes and MUST be identified as excluded.
- **AND** The output MUST NOT imply actual compiler invalidation or runtime reachability.
- **AND** The tool MUST refuse unknown or duplicate IDs or direct imports, invalid used graph fields (including integers outside the signed 64-bit domain and invalid entry state), and graphs exceeding 4,096 modules or 65,536 import edges.
- **AND** Refusals MUST NOT emit a partial impact report.
- **AND** Existing retention modes and the Windows held-manifest reader MUST stay unchanged when not selecting `--affected`; the new mode MUST NOT read paths named in the input.
