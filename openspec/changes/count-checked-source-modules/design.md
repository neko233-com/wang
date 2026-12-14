## Context

`Build.files` tracks present loader inputs, including manifests and lock files. Compiler-embedded Wang modules need not exist on disk. Filtering that list by extension cannot count the checked program.

## Goals / Non-Goals

The count should agree with the checked modules used for the entry ID, archive names and native retention records. It is not a measurement of linked sections, file watches or code remaining after trimming.

## Decisions

Read the checked module vector's length once when writing the shared manifest. The loader already assigns a single module ID to each resolved source, including repeated imports and embedded transitive packages. No new traversal, sorting, I/O, dependency logic or path disclosure is needed.

## Risks / Trade-offs

Consumers comparing old and new reports may see corrected counts. A configuration change can still change the count by selecting a different source graph, but the configuration file itself contributes no source. Lock validation and archive byte order stay unchanged.
