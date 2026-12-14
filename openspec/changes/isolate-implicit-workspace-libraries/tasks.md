## 1. Member-local library planning

- [x] 1.1 Scope the output plan in `crates/wang-cli/src/{main,workspace_output}.rs`, retain explicit slot selection and write-free preflight.
- [x] 1.2 Document the path migration in `docs/project.md` and add focused metadata and preflight coverage in `crates/wang-cli/src/workspace_target_tests.rs`.

## 2. Local acceptance

- [x] 2.1 Strict specification validation and filtered Windows command tests.
- [x] 2.2 Check the integrated CLI in a fresh caller directory against explicit-output reference files. Do not execute the generated programs.
