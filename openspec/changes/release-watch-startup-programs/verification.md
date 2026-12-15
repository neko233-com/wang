# Windows x64 startup ownership check

Source `fa1907bab818481e947ade82229cef9ec6b34fa5`,
tree `923cb20a509295dd4e4ff558026719a01ad6c906`,
parent `c2d95c414d49812cb58d83fcbddb82cf617dc537`.
One fresh private target, locked offline Cargo with two jobs, dev/test debug zero,
Wang environment overrides absent. The two commands in tasks 2.1–2.2 ran
sequentially, each with JSON compiler-artifact reporting. No other Cargo root
was observed at either admission.

- `run_start::tests::source_watch_startup_releases_the_first_program_only_after_replacement`
  passed (1/1, 44 filtered, 0.04 s). The actual CLI test image used a finite
  in-process source build, VM and buffer host. It recorded the checked watch
  baseline, observed 11, rejected a valid library without an application entry
  with `E_HOT_RELOAD_ENTRY`, observed 12 on the unchanged program, then 22 on a
  compatible replacement. Weak witnesses showed the rejected candidate went
  away, the old program remained until replacement, and dropping the VM
  released the replacement even while the observer and slot were held.
- `wang-host --lib` passed **cargo check only**. Both archive handoffs compiled;
  neither was exercised as a live archive watcher. The CLI unit build reported
  the normal partial Windows runtime warning for missing log, sync and types
  objects. No native product was linked or claimed.
- Both strict checks in task 2.3 passed with empty stderr. All four bounded
  Windows Jobs enrolled before execution and closed with root exit 0, both
  streams at EOF and zero active members naturally. Immediate active counts at
  root exit were 0, 1 (unidentified, drained naturally), 0 and 0 for test,
  host check, change and canonical spec respectively.

This does not measure a background watcher, DLL execution or unloading, native
code lifetime, memory usage, or retirement while another real owner is active.
Intake logs acknowledge the offer, not a successful commit.

## SHA-256 evidence

```text
inputs.json             9DFABB8A51517165FFF75C049226E77344032900F1E96A6026C4683C15931C55
core compiler artifact  D1A9FB325CE5CDCB42920EEFE1E3368638E6FE4A02449A6BB379B928350BA40C
core-deps.json          DE91C1CA0B44B97A13E316EFA3BE979B01BE7498A1ADD688A2050F4B0073CF1D
core depfile            E0F5C605546B19772AC02037F12550FD85D5E7BF77AF48744A0084CFBFEB85DF
test compiler artifact  6638D45E2A34C67CE103DC1BF975D23B03EED3A83D94C0ED399357527C22B1B1
artifact.json           EE307F8D930966CD036DC97718D0F1C70A24925B1BDBE9220920CFBCBC62E92E
test PE                 E14D0B4108303B741BC4FC8F730361ED00274CDD7EAA51B44786436475A9AB9C
test depfile            E3B6396B200BEF7A89F1EBF4AA4E1848014350A8AA10E2D6D4ECF885E732CB53
test stdout             BC7A5C5C19104BC04D372A236BB9AE1553949224DE12C3460F3D666BDCBC8BD7
test stderr             6CD3C2928F50535DC459DFD16C9315D79374FF14DE06435DB68AD982C8599F4D
test Job                9A907D9ED5CB8BD7E0841B767CE4A8E44398CAC43DA74B709890F5A8D80BE75E
host compiler artifact  196CD3C586A29F18E9E60594E58EE1B1CEDF96115F6D89A0B4905104828C9197
host-files.json         9AF0FE77779BA1AC7DB2396454AAB7C8247D6F7A0C3369D45B1248ADD18F8D8D
host metadata           C5CB6CED3FA7206E062505A542F223C1F3E2DA5FD8F60F53F5E2313D47EE1809
host depfile            B3B71155EF9273703F78D1B614728E38BFE9EBBBDB09450DD3CD4161CF7CCF19
host stdout             DC3213AAB2443BFCA888AB2F83A718603C7284D84EABAEDA374D187815E2A9DB
host stderr             35B117C84DFF68D41C20E3BBBE344E2716B67AECAA1A070A723AB548C2804DD1
host Job                2E9A09BEF95748672C6F1BB9C9FE54BFB57C318C307BB7B7C9A721217F911011
change stdout           B2799AAED677BD1E55753CACF4FF0CEA4C5059CA7057D04289C08CF9B8AA9D23
change Job              470DFE51F193701A6BCEEB9AB6F664436A22C81C9B2C25B0434A6DC1D03C7CF9
canonical stdout        F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB
canonical Job           D47C011775A895814EC4CCF161C012B828838904DC49A816A2B5B9C072B3180C
```
