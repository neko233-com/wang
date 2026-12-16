# W161: opt-in private labels for Win64 console builds

On Foshan, three focused CLI tests passed in two concurrent Windows Jobs. The option is off by default, requires the ordinary standalone Win64 console/server path and no plugins, and rejects incompatible modes before any output. The actual in-process packaging check refused GUI mode without creating output, then ran the production console packaging helper on the tiny authored fixture.

The console smoke produced exactly five fixture or output files totaling 7,743 bytes. Its PE and COFF matched the independently verified W158 opt-in outputs byte for byte. The basic pack manifest contained no retention report. This verification did not launch a standalone CLI or the generated executable, or claim GUI support.

Both jobs exited naturally, closed the output streams, and left no active process. Only exact empty owned scratch directories were removed; the canonical small fixture and output evidence were kept. No full regression or hosted CI was used.