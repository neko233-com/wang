# Order ordinary Channel.Close against root close

In the Windows x64 MSVC VM, an authenticated ordinary worker's
`Channel.Close()` uses the same slot-then-owning-ledger commit as send and receive.
A root close that has already won rejects the worker call as cooperative
cancellation. This leaves the shared channel open and its contents intact, and
the rejected call emits no channel notification. A channel close that committed
first persists; it notifies waiters only after both locks have been released.
Already buffered values retain FIFO order. New sends to a closed channel still
fail, and repeated ordinary close remains idempotent.

The bounded Core fixture orders both outcomes at the real checked worker's
precommit fence. A distinct peer checks the same buffer, including a zero value,
then attempts a new send after draining it. The root retains its original
diagnostic and the worker completes or cancels and retires normally. This
source tranche has not yet been built or executed.

The gate applies only to the existing owning-root worker route. Holding a
channel does not confer scope authority. This does not change native or other
execution modes, broaden ordinary cancellation, alter wake scheduling for
unowned calls, or make blocking receives release their worker.
