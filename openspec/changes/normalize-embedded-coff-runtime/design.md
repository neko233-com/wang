## Decisions

Keep the original section records and section indices, but make compiler debug and checksum sections empty. Clear their dependent Section Definition length, count and checksum data. Fail explicitly if any retained section relocates to removed metadata. Do not change how arbitrary user objects are parsed or add a stripping step to native executable generation.
