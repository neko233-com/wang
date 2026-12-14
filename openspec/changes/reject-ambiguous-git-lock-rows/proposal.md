## Why

Normal resolution and lock rewriting accepted the first matching Git pin while durable identity queries rejected multiple matching rows. Reordering a lock file could change the selected commit, and an update could destroy the conflicting evidence.

## What changes

Reject more than one row matching a selected dependency name and literal Git origin. Check before accessing that dependency cache, including on update. Reject a newly built lock with duplicate Git keys before writing it. Keep local path overrides local. No new file format, public command, external repository, or network access for the tests.
