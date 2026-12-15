## Lifecycle

The CLI watches in process. It is the integration fixture, not a reload callback, that owns each CLI. Source runs can remain live until the test dismisses them; archive runs must prove a natural successful exit. Keep the existing creator, private handle list, suspended Job membership check, separate pipe pump and bounded reap. Never assign a running PID after creation.

Create the supervisor before starting the CLI. Publish identity only after resume. A test-only observer forwards complete lines in each stream, retaining partial UTF-8 until the next poll. On cancellation a partial last line is not a message. No order between streams is promised. Only fixed argument words and the fixture environment are supported.

A watch has a 45 s execution cap and the existing 2 s cleanup cap. The owner waits up to 8 s for startup or natural finish; Drop requests cancellation and waits up to 4 s for the completion channel rather than joining a blocking reader. Completion is sent after capture returns and both line senders close. A missing receipt fails the fixture; on existing unwind preserve the original cause. Keep the independent outer Job for process-creation stalls or supervisor failure. This is not a general solution for CLI Ctrl+C, arbitrary descendants or non-Win64 tests.
