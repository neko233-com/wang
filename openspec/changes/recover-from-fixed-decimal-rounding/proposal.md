## Why

Game price sheets and scoring rules need to reject an inexact or invalid decimal without aborting the whole import. The exact decimal package has a rounding operation but only returns a string on success; legacy errors panic. It also routes a cut to a fixed decimal scale through a general division by one.

## What changes

Add decimal.try_round, returning an explicit checked status and the formatted value only on success. Use the same decimal digit cut for try_round and legacy round. Preserve all existing decimal modes, scale limits, legal formats, legacy panic text/order, and general divide behaviour. No new runtime operation or host dependency.
