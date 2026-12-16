The checked scalar proof uses the shared `Division` operation for `/` and `%`. The checked
result, dividend and divisor must all be `int64`, or all be `uint64`. Both operands must pass the
existing closed scalar/helper proof and its proof budgets.

Zero remains the existing numeric trap. A worker or helper uses its existing failure and cleanup
successor; a surrounding call does not evaluate a later argument after that failure. A nonzero
divisor uses unchanged arithmetic, including the shared signed `MIN / -1` and `MIN % -1` repair.

Mixed types, narrower integers, floats, unproved casts and other binary operators gain no new
admission. Detached, resumable, hosted and other legacy paths do not acquire this recovery route.
