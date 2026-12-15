# An independent Close wakes an already-armed empty relay

This source-only witness uses the existing checked Windows x64 MSVC ordinary
relay. There is one real worker. Fresh main returns 23 independently; the
marker job retires and both slots name the same receive registration, armed on
an open, empty input. A separate, unowned peer uses the actual checked
`Channel.Close()` method once. Neither VM sends any data to either channel.

Expect one queued check and one closed-and-empty claim at epoch zero, with no
rearm, delivery/dequeue or relay output. Input is closed and both FIFO buffers
stay empty with unchanged backing capacity. Both weak backlinks and the owning
index entry are gone, the registration is no longer upgradeable, the ordinary
worker follows its existing Completed outcome, and its body and worker retire.
This is an ordinary worker diagnostic, not failure of the independent main.

Run only the exact Core selector
`interp::root_cli_bridge::tests::fresh_ordinary_empty_channel_close_wakes_the_armed_relay_once`
with `--exact --test-threads=1 --nocapture` and capture stdout and stderr
separately. Expect exactly one LF-terminated stderr line:

    [wang] coroutine `relay` failed: runtime error: channel is closed for receive

The source fixture emits nothing to stdout; the ordinary Rust test harness
may. This adds no measured result yet and does not repeat the W89 rearm or
cancellation witness. Only the Windows source VM empty-close case is in scope;
ABI 2 close, buffered-close precedence and Win64 native behavior are not
covered by this test.
