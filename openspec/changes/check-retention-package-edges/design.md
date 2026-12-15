## Design

The native writer records a module's checked import targets and serializes
package pairs as the declared package name and target ID. The Wang reader
first retains all existing module and direct-import checks. On a row with
package entries, it checks each exact two-element tuple and tests the
target in the set of that same row's direct import IDs. Package declaration
repeats remain unchanged; a local file edge need not have a package tuple.

Errors remain ordinary `Explanation` results with a build-local module ID,
not a runtime exception. Neither the reader nor the CLI reopens the image or
derives granted capability, emit/reachability, or path identity from the
manifest. No change to the writer, wire format, dependency rules or tooling
permissions is needed.
