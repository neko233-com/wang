# Plan checked ordinary Task captures

Give Windows native ordinary task argument lowering a private, ordered ownership
classification for exact scalar and `Arc<int64>` captures. Use it in emission,
rather than inferring cleanup authority later from the invocation's slot bits.

This stage does not implement task invocation rollback, admission denial,
disposal or record retirement. Other launch modes and captures keep their
existing behavior without becoming eligible for the private checked plan.
