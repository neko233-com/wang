## Design

Keep the check result structured until the output mode is known. In single-project JSONL mode, a checked failure writes the existing diagnostic rows and exits 1 without the generic text footer. An unlocated setup failure uses the existing plain diagnostic with null location. Text and workspace reporting keep the existing summary path. The separate versioned query retains canonical ordering and UTF-8 spans; no fields or order were added to the legacy stream.
