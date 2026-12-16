## Rate and resource bounds

One input interval contains target-rate ticks; one output interval contains source-rate ticks. Consume only their overlap, accumulating each channel independently. Divide by actual covered ticks with nearest rounding and ties away from zero. The final partial interval is normalized over actual input rather than padded with zeros. Output frames equal the ceiling of input frames times the rate ratio.

Validated RIFF frame/address bounds constrain duration and sample-times-rate products to signed int64. Sample means cannot exceed PCM16 endpoints. Capture and parse limits bound input and chunks; separate frame and byte budgets bound output before sizing it. Running work grows with input plus output frames and requires no intermediate PCM array. Equal-rate samples are copied into a canonical container; metadata is not preserved.
