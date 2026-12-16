# Optional private labels for the ordinary local Win64 GUI

The default is unchanged. The opt-in is supported only for the ordinary
local Win64 MSVC self-linker, for server (console) or app (GUI), with
plugins explicitly disabled. It does not change startup, calling
conventions, host/plugin/launcher/player layouts, VM/archive protection,
platform signing, or session/distribution policies.

The ignored CLI libtest selector
`private_symbol_build::tests::win64_private_gui_symbols_pack_parity`
requires `WANG_TEST_PRIVATE_SYMBOLS_CLI_DIR` to be a new, empty
runner-owned directory with no reparse-point ancestors. It does two real
in-process links from one tiny authored source and never launches a GUI
or other process. It emits one `private-symbol-gui-parity/1` receipt
with source, manifest, two objects, two PEs and two pack report hashes;
their combined bytes must fit in 8 MiB.

Both images must be AMD64 PE32+ with native Windows GUI subsystem and
matching entry RVA, named imports and exports; no appended host is
permitted. The expected local COFF name changes, while public/main
labels remain global. The ordinary pack's optional coarse retention
report is intentionally omitted by the opt-in path; the full remaining
public report must match exactly. The existing console fixture remains
separate and the console API keeps its original behavior.

An independently authorized runtime witness can run the two measured
EXEs in separate owned cap-one Windows Jobs with no source or player
sidecars and a bounded deadline; expected exit code is 42 with no output.
That execution is not part of the fixture. Verify physical EOF and
naturally empty Jobs, then preserve receipts and clean exact owned files.
