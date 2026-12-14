## 1. Documentation

- [x] 1.1 Reconcile CLI selection and explicit rejection in the packaging spec with current code.
- [x] 1.2 Update the four open library checklists without checking off any acceptance work.
- [x] 1.3 Label both selfhost records as historical without removing results.

## 2. Focused checks

- [x] 2.1 Validate the documentation change and affected specifications with strict OpenSpec.
- [x] 2.2 Check the patch, retained task states, relative links and distinction between active and historical paths.

## Evidence and limits

- OpenSpec strict validation passed for this change, wanglib-packaging, add-csvstream-ledger, add-stdlib-baseenc, add-uri-and-utf8 and add-wang-flags. This is not an archive operation. The CSV, base encoding and flags changes report existing ADDED headers already present in their main specs. Those earlier deltas are unchanged and still need reconciliation before archival.
- Checked all 22 local Markdown links in scope, exact R2 delta text, the five unchanged open task states, original historical digest, and whitespace. No Wang example, CLI test, Cargo build, release or platform script was run.
