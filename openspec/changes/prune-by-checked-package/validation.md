# Checked direct package pruning · Windows x64 MSVC

Measured source `de061b41e52801ac9d0454439f8099017301470a`, tree
`c6f329cb25be4ec1eb846c336aa2b7df4593e5c6`. The [focused plan](verification.md)
was exercised locally with compiler experiments and external C override unset,
debug info disabled and existing runtime objects unchanged. No full-suite claim.

## Gate and recovery

- First attempt on `482624e16602572345773b3c7588e7f843a87ce4` stopped at
  Rust E0425: an older private cache-test helper referenced the former
  `build_bin_impl` entry. Cargo exited 101 before running any test. The
  corrected source restored forwarding and supplied an empty explicit-key set
  for that legacy fixture; no assertion was dropped. Only the corrected
  candidate produced the following results.
- On the corrected source: 1/1 exact cache test and 2/2 CLI integration tests
  passed. Both strict validations in the plan passed. The integration test
  supplied the production CLI, also used for [offline comparisons](../verify-local-archive-bytes/validation.md);
  there was no second CLI build.
- Cache-test executable SHA-256 `637847ECBADCB0E39759D1A662901748DF09980C1AFCA7E40AE4C0444F8F826B`;
  integration executable `F20B1534EC51BA5A8928D24DC8582A62D8B0B188DE54B08C61A0241106D97053`;
  default CLI `DD17F8D7A2D7B36961C3A705F3549FF27CAEE01B3619AFE48FAC6E124E9CFD0A`;
  CLI depfile `D5712EA6023178AD426316ABC31A3D87F3B27A86B2F22B9D91CB51C767B3C2A2`.
- The cache comparison used the test identity only. Exact case variants mapped
  to the same owner but yielded different keys. A repeated request matched;
  no request and literal legacy `pkg:tone` were distinct from the explicit key.
  No persistent authenticated-cache hit was claimed.

## Checked graph, real objects and executions

The two direct packages and their shared dependency all declared
`palette` 2.0.0 with the same entry name. `mirror` selected the same owner
as `Tone`, while `tone` selected another. A second `Tone` inside the first
package selected the shared dependency. Seven checked module rows included
both file helpers and embedded `minstd`. Each successful build used
`build-bin . --no-plugins`, checked the declared exclusions/reasons against
the graph, parsed actual AMD64 COFF and PE, searched both for five separate
markers, and ran the PE. Output had to equal the source VM order with only
the excluded initializer lines removed; `minstd.step(1)` still produced 48271.

| Request | Markers present (day pair, night pair, shared) | PE stdout SHA-256 |
| --- | --- | --- |
| none | 11 11 1 | `EB716ECF740989598C1FEBCA235790B8602C52C11F2F45D73FC3E486470B286B` |
| `pkg:Tone` | 00 11 1 | `6892ECE7D0B5ACC8AFDDB761C9D0017E0ABFB219095DB6EEDDE0A1069218B53A` |
| `pkg:tone` | 11 00 1 | `001062C399D0BF6B225864FA0A3475BED79597A2DD1B51753C0E3594642FFC45` |
| bare `LiB` | 00 00 0 | `D925C497D714407B4F11212FF1EFD653ADDBE7E053CFF60C0FBD02CFF5BC417F` |

The legacy row is a stem cut, not package-wide exclusion: helper rows were
not selected, but without reachable callers their markers were absent.
A newly encoded archive (`607D94FC8527E378E7266289A097F192904630E61F489C30B6A82FCCE14C5E8D`)
ran in a directory containing only that file after the temporary source was
removed. VM, unpruned PE and source-free archive stdout were byte-identical.

Six refused builds exited 1 with the expected diagnostic and no new product:
a local alias, transitive-only key, embedded key, transitive profile deny,
call via the second key of an excluded owner, and mixed relative-file/package
ownership. This does not establish arbitrary orphan elimination, function-level
pruning, Git provenance, or a platform-wide modules contract.

## Measured product SHA-256

```text
plain  COFF FA4B832CF7D9D3E7170D05FBB780E408D9371C6FC8D7463AA44509573F3120CD
       PE   ED724A9E0038D9B54ED9489005F6D71D4B24256AC357EA031E165787BCC3BE5C
       JSON 84238119C5E2C0B8935C7E8B1659F73AC4DCB0BCF73BC883B7E70E5DCEFE0AE8
day    COFF 8739B9A1E471196E0C82ABF61133A03EA911DF54AEA71C893B1921FD6FE5DDEB
       PE   CE4D7A131ECF60D79B8AC7BC4042CC5B2ED3F7ADCCEF2BEF887EF053245FD6AC
       JSON F979388961DB74E1D8ED4F207D1564A81873D4C7E5A6A57E6603381A5AF16817
night  COFF 679310A12678C239DAF31554E019261A4F75A7B3052D09BA14C3EB52AA2325C2
       PE   6023C75CCB53632DDB0DB639A90A09D6BDEA442391451ED131AB07679600B9A9
       JSON 537AB296EB0FDD29EBB7B9172E8ACB021EEB20B2C565EC09DA296751A1DD45F3
legacy COFF 2DE4B315A9550BE9A2D9E51C6C70CFB899041DFC4C0278AE9FDED76666554035
       PE   31671882656281DEAF0A6BF1B5C349C77A6CD73FEB747C71E7C33375ABD62A99
       JSON 2483E69715E97D5ED6A8F4BBAF70F9935195A2FB1B0EA29B09D85278F07C2935
```

The native fixture made 17 bounded child calls with pre-enrolled Jobs and
20-second limits; their capture checks reported no issues. The joint run
had 12 outer Jobs: three Cargo invocations, five CLI calls and four strict
checks. All reached the expected root exit, both stream EOFs and zero active
members. For each Cargo invocation (and the separate first compile failure)
one unidentified member remained after root exit and EOF; only that Job was
stopped and waited. The nine CLI/spec Jobs drained naturally. The initial
failure is not counted as a pass. No process was selected by name.

Joint receipt index SHA-256:
`C4C45F0A2EAC2F38BA6635D08F1C03DFCF6BFAAFFC0D97A9FB939AF38A0321DB`.
