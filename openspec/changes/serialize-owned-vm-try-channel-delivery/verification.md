# Verification status: pending

Source pin: `3facaa74a08e5e864e8220c62d625b122bfa5566`, tree `b0518a7329cb4c4085f7bc01e227672c6a2322ad`. This is a source/design record, not a report of executed tests.

## Planned real ownership checks

The three focused Rust cases are `owned_try_channel_send_close_first_retains_empty_queue_with_and_without_growth`, `owned_try_channel_receive_close_first_retains_zero_and_the_next_payload` and `owned_try_channel_committed_transfers_survive_later_close_exactly_once`. Observe the real worker's bound/running/retired history and the independent peer's actual queue. Order the growing send both before and after root close, preserve the initial closure diagnostic, and document the observed queue result instead of inferring it from a task disposition.

## Planned healthy portability checks

The exact `tests/fixtures/owned-try-channel-transfer.wang` source is 974 LF bytes, SHA-256 `9C4E12B585453BD2B2F25293A4BFAE3C2741822F07CED61E383645234782FC1F`. Its expected stdout is 24 bytes, `channel transfer passed\n`, SHA-256 `71E1AA62C0E80C40506C34487ED275A7E105F6611149D89A61ACB72D3887F92D`. The fixture deliberately uses the actual scalar zero payload, a full queue refusal, and independent fallback argument side effects. Require identical bytes from the checked source VM, isolated cold archive load with no loose source/manifest, and genuine Win64 self-linked PE without plugins.

The expected ABI2 header has one `src/main.wang` source, no required modules, no package links, and the default empty policy. These are expected rather than measured values. Native root-close timing is not in this gate. Nothing here changes or credits ordinary Join.
