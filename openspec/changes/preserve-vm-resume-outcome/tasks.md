## 1. VM delivery

- [x] Carry a frozen target status or cycle refusal through both registration orders and the queue.
- [x] Retain the checked Join boolean contract at consumption without a second target query.

## 2. Evidence

- [x] Inspect queued results for success, cancellation, failure precedence and cycle refusal, with child draining and actual VM consumption.
- [x] Exercise existing single-worker dormant and queued waiter cancellation tests.
