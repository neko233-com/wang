## Why

Wang's JSONWire can scan tokens and read exact integers and decoded strings. Editors cannot yet safely form new quoted UTF-8 keys or compact checked JSON without routing through a DOM that may collapse duplicates or change numeric spellings.

## What Changes

Add bounded JSON string quoting and lossless non-whitespace compaction in the existing Wang module. No scanner, DOM or key policy changes.
