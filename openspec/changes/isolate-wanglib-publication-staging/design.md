## Decisions

Reserve the sibling with exclusive create and bounded collision retries.
Write and synchronize before closing and renaming in the same directory.
A failed write or rename never truncates the existing output. We do not
promise order between concurrent successful publishers or crash durability.
