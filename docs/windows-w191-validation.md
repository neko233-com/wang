# W191: Refuse hot reload when distinct keys would become equal

An ordinary VM hot reload now rejects a narrow class of ambiguous Map and Set migrations. When removing a field from a nongeneric class with flat scalar fields makes two previously distinct keys equal, the candidate reports the conflicting collection entry instead of silently adopting an ambiguous state. The old VM remains available. Already-equal keys and noncolliding migrations do not trigger this new check. Nested, floating-point, interface and other layouts are not claimed.

Foshan ran two focused in-memory Windows x64 cases once each. Both verified a deterministic rejection, that the incumbent checked build remained active and runnable, and that a noncolliding update could succeed. Neither test materialized game data. Both processes exited naturally and were reaped; their empty working directories were cleaned. The tests do not claim byte-for-byte inspection of all live state following rejection.

Measured combined source tree: 3f6a1f6313f17723e7d5a96b1b8b0b8e5fc1d9d7. The three W191 files were published byte-for-byte from that tree; the separate resource budget work was not part of this milestone. This does not sign off all hot reload, collection or player-ship workflows. Overall estimate remains 79.30%, foundation contracts 7/25. No full regression, hosted CI or other platform run.
