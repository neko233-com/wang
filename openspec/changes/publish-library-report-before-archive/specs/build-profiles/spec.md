## ADDED Requirements

### Requirement: Commit the ordinary library archive only after its required report

The ordinary `build-lib` and `build --mode lib` paths SHALL prepare the required sibling `<stem>.pack.json` before replacing the watched archive. Only successful completion of both writes SHALL emit the archive success message. The report remains build metadata, not a load permission.

#### Scenario: Another reader prevents report preparation

- **WHEN** a Windows reader denies write sharing on the required report and a changed package is built to the same archive path
- **THEN** packaging SHALL fail without replacing the old archive or report, without announcing success, and without leaving its archive staging file. A retry after release SHALL publish both new outputs.

#### Scenario: The report is an alias

- **WHEN** the existing Windows report is a reparse point, a non-file or a multiply linked file
- **THEN** publication SHALL refuse that report before overwriting its contents or committing the archive.

#### Scenario: A report exceeds the rollback budget

- **WHEN** either the intended report or an existing report exceeds 16 MiB (16,777,216 bytes)
- **THEN** publication SHALL identify the over-limit report and fail without changing either output. It SHALL check the intended length before reserving the report and the existing length through the reserved handle before allocating or reading the backup.

#### Scenario: The final replacement fails

- **WHEN** the archive rename fails after report preparation
- **THEN** the writer SHALL attempt to restore the previous report bytes or remove only its own fresh report. On Windows it SHALL retain the reservation through this decision, using the same handle. A failed rollback SHALL be reported after the primary publication error.
