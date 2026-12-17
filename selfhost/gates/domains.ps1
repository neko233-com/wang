# Dot-sourced by compile.ps1. Inputs are identical on the host and in Kiri.
$domainErrors = 'selfhost/gates/fixtures/domain_errors/main.wang'
$domainCases = [ordered]@{
    decimal='invalid int32'; badaddr='invalid socket port'; stale='unknown network handle 1'
    wrong='handle 1 is not a TCP stream'; listener='handle 1 does not support timeouts'
    timeout='udp recv on handle 1'; window='recv_into range 1..3 out of bounds (buffer length 2)'
    bigwindow='recv_into range 9223372036854775807..9223372036854775809 out of bounds'
    negative='recv_into range -1..1 out of bounds'; noserver='unknown server handle 123'
    restart='server already started'
    pop='pop from empty queue'; peek='peek on empty queue'
    surrogate='invalid json'; low='invalid json'; trailing='invalid json'; comma='invalid json'
    leading='invalid json'; missing='invalid json'; nonfinite='number out of range'
    depth='recursion limit exceeded'; remove='cannot remove the root json value'
    range='json array index out of bounds'; expand='json array expansion too large'
    bool='json value is not a bool'; type='json.put requires an object'
    ordered='json.order object expected'; overflow='ordered integer out of range'
    padding='invalid base64 padding'; bits='invalid base64 trailing bits'
    digit='invalid base64 digit'; length='invalid base64 length'
}

function Test-DomainErrors([string]$Program, [switch]$Isolated) {
    $label = if ($Isolated) { 'stage3' } else { 'seed' }
    $c = "$log-$label-reject.c"
    Capture $c @($Program,$domainErrors,'c') -Isolated:$Isolated
    if ($Isolated) { EqualBytes "$log-seed-reject.c" $c }
    Link $c
    foreach ($pair in $domainCases.GetEnumerator()) {
        Capture "$log-domain-error" @("$prefix/app$ext",$pair.Key) $pair.Value -Isolated:$Isolated
    }
    "PASS $label rejected $($domainCases.Count) invalid JSON, queue, codec, decimal and network operations"
}

# Embedding is required for standalone rebuilds. Fail if the two copies drift.
$native = [IO.File]::ReadAllText("$root/crates/wang-aot/src/runtime_types.c").Replace("`r","")
$embedded = [IO.File]::ReadAllText("$root/selfhost/back/codec.wang").Replace("`r","")
foreach ($part in @(
    @{start='static uint32_t t_rotr('; end='static void t_sha1_compress('}
    @{start='static void t_sha1_compress('; end='static void t_hmac_sha256('}
)) {
    $a=$native.IndexOf($part.start,[StringComparison]::Ordinal)
    $b=$native.IndexOf($part.end,[StringComparison]::Ordinal)
    if ($a -lt 0 -or $b -le $a -or !$embedded.Contains($native.Substring($a,$b-$a).TrimEnd())) {
        throw "Embedded digest runtime is stale: $($part.start)"
    }
}

# Use a distinct path key, not a basename filter or an allowlist of passing suites.
function Add-ConformanceSuites {
    $vectors = @(Get-ChildItem -LiteralPath "$root/tests/conformance" -Recurse -File -Filter '*.test.wang' | Sort-Object FullName)
    if ($vectors.Count -lt 83) { throw 'Incomplete conformance tree' }
    $n=0
    foreach ($item in $vectors) {
        if ($item.LinkType) { throw "Linked test: $item" }
        $path = [IO.Path]::GetRelativePath($root,$item.FullName).Replace('\','/')
        $suites["conformance-$n.test"] = $path
        $n++
    }
    "Staged $n conformance suites for independent compilation"
}

# Counts alone cannot detect swapping one test for a duplicate. Match the
# synthesized runner to the original declarations, including order and ID bytes.
function Test-VectorIdentities([string]$Path, [string]$Code) {
    $source = [IO.File]::ReadAllText((Join-Path $root $Path))
    $decls = [regex]::Matches($source, '(?m)^@Test fn (\w+)\(')
    $calls = [regex]::Matches($Code, '(?m)^test_begin\(str\("((?:\\x[0-9a-fA-F]{2})+)", (\d+)\)\);\r?\n(w\d+)\(\);\r?\ntest_pass\(\);')
    if (!$decls.Count -or $decls.Count -ne $calls.Count) {
        throw "Runner size mismatch in $Path ($($decls.Count) declarations vs $($calls.Count) calls)"
    }
    $ids = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $targets = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    for ($i=0; $i -lt $decls.Count; $i++) {
        $name = $decls[$i].Groups[1].Value
        $call = $calls[$i].Groups
        $encoded = [Text.Encoding]::UTF8.GetBytes($name)
        if (!$ids.Add($name) -or !$targets.Add($call[3].Value) -or
            $encoded.Length -ne [int]$call[2].Value -or
            [Convert]::ToHexString($encoded) -ine $call[1].Value.Replace('\x','')) {
            throw "Wrong generated test identity in $Path at index $i ($name)"
        }
    }
}
