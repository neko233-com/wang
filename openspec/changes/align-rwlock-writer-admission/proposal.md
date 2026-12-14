## Why

Windows native CI observed a queued writer exhausting its budget continuously behind newly arriving readers. In the VM, separate atomic loads and stores also left admission and exclusion split across multiple transitions.

## What Changes

Make admission atomic, block new readers while a writer is queued, and withdraw any timed-out request. Do not claim strict FIFO or a real-time scheduling guarantee.
