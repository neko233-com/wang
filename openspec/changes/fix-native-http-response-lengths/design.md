## Decisions

The literal arrays have static storage. Pass `sizeof(array) - 1` to the existing copying constructor so that the implicit terminal byte is never appended. Header boundaries remain explicit CRLF. Body length comes from the Wang string, not C strlen or scalar count. Do not trim or reject caller-supplied NUL.

## Scope and rollback

Use the existing VM formatter as the contract; test using separately specified host bytes. Keep the exact same response fields, status reason lookup and signatures. No transport, request handling or full HTTP conformance claims. Replace the marker-checked Types object only together with matching source. A rollback must restore its matching object and keep the response gate unapproved.
