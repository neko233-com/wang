# Await one locally produced deadline from a checked continuation

Use the existing Task launch, scope, deadline service and ready queue to let a
checked Wang coroutine start once, produce one local deadline, and release its
worker until the timer settles. The first slice has one immediate local Join,
no exposed local timer handle and no changes to ordinary synchronous async
invocation, native public ABI or general asynchronous I/O.
