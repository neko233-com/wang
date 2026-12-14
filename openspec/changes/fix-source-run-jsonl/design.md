## Design

Dispatch the existing explicit JSON option only after archive selection and only for a single source run. Use the normal project, profile, checked build, and VM evaluation path; report its structured diagnostics through the existing JSONL renderer. A diagnostic failure exits directly rather than returning a string for the outer command footer. Program exit codes remain separate from diagnostics.
