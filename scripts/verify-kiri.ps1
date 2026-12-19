#Requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Commit = 'HEAD',
    [ValidateSet('Smoke','Stable')][string]$Scope = 'Stable',
    [ValidateRange(1,16)][int]$Jobs = 4,
    [string]$Context = 'kiri'
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = (Resolve-Path "$PSScriptRoot/..").Path
$registryVolume='wang-kiri-ci-cargo-registry-v1'
$name='wang-kiri-ci-' + [guid]::NewGuid().ToString('n')
$id=$null
$result=$null
function Kiri { docker --context $Context @args }
function New-Ids { return ,([Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)) }

function Check-CaseIdentities([string]$Evidence) {
    $list = Get-Content -LiteralPath "$Evidence/discover.out" -Raw -Encoding utf8 | ConvertFrom-Json
    if ($list.format -cne 'wang-tests/1' -or !$list.ok -or !$list.runnable) {
        throw 'Expected successful, nonempty Wang discovery.'
    }
    $expected = New-Ids
    $skipped = New-Ids
    foreach ($row in $list.tests) {
        if ($row.skip_reason) { $dest = $skipped } else { $dest = $expected }
        if (!$dest.Add("$($row.file)::$($row.function)")) { throw 'Duplicate case in discovery.' }
    }
    if ($expected.Count -ne $list.runnable -or $skipped.Count -ne $list.skipped) {
        throw 'Discovery reported inconsistent case counts.'
    }
    foreach ($mode in @('vm-serial', 'vm-parallel', 'native')) {
        $actual = New-Ids
        $actualSkips = New-Ids
        $file = ''
        foreach ($line in [IO.File]::ReadLines("$Evidence/$mode.out")) {
            if ($line -cmatch '^== (.+) ==$') {
                $file = $Matches[1] -creplace '^(/work/|\./)', ''
                continue
            }
            if ($mode -ceq 'native' -and $line -cmatch '^test ([^:\s]+) \.\.\. ok$') {
                if (!$file -or !$actual.Add("$($file)::$($Matches[1])")) {
                    throw "Missing file or duplicate test in $mode."
                }
            } elseif ($mode -cne 'native' -and $line -cmatch '^test (.+\.test\.wang)::([^:\s]+) \.\.\. (ok \(\d+ ms\)|skipped)$') {
                $relative = $Matches[1] -creplace '^(/work/|\./)', ''
                if ($Matches[3] -ceq 'skipped') { $dest = $actualSkips } else { $dest = $actual }
                if ($relative -cne $file -or !$dest.Add("$($relative)::$($Matches[2])")) {
                    throw "Test outside its file or duplicate in $mode."
                }
            }
        }
        if (!$actual.SetEquals($expected) -or ($mode -cne 'native' -and !$actualSkips.SetEquals($skipped))) {
            $missing = @($expected.Where({!$actual.Contains($_)}, 'First', 5)) -join ', '
            $extra = @($actual.Where({!$expected.Contains($_)}, 'First', 5)) -join ', '
            throw "$mode differs from discovery: $($actual.Count)/$($expected.Count), missing [$missing], extra [$extra]."
        }
        $actual | Sort-Object -CaseSensitive | Set-Content -LiteralPath "$Evidence/$mode.ids" -Encoding utf8
    }
    return [ordered]@{ passed_per_backend = $expected.Count; vm_expected_skipped = $skipped.Count; matched = $true }
}

Push-Location $root
try {
    $sha = git rev-parse --verify "$Commit^{commit}"
    if ($sha -cnotmatch '^[a-f0-9]{40}$') { throw 'Expected a single resolved git commit.' }
    $evidence = [IO.Directory]::CreateDirectory("$root/build/local-ci/kiri/$sha/$name").FullName
    $tar = "$evidence/source.tar"
    $imageIdFile = "$evidence/image.id"
    # Use the requested commit for the harness and Dockerfile too. Never bind
    # the live checkout or the Docker socket into a test container.
    git archive --format=tar --output=$tar $sha
    $contextDir = [IO.Directory]::CreateDirectory("$evidence/image").FullName
    tar -xf $tar -C $contextDir --strip-components 2 scripts/kiri-ci/Dockerfile
    Kiri build --platform linux/amd64 --load --iidfile $imageIdFile $contextDir
    $image = (Get-Content -LiteralPath $imageIdFile -Raw).Trim()
    if ($image -cnotmatch '^sha256:[a-f0-9]{64}$') { throw 'Expected local image ID.' }
    $server = Kiri info --format '{{.OSType}}/{{.Architecture}} {{.ServerVersion}}'
    # Kiri on Apple Silicon reports its Linux/aarch64 engine while running
    # linux/amd64 containers through its x86 emulation layer; confirm the
    # candidate container itself is x86_64 before accepting that host.
    if ($server -cnotmatch '^linux/(x86_64|amd64|aarch64) ') { throw "Expected a Linux Docker engine: $server" }
    $id = Kiri run -d --rm --name $name --pull never --platform linux/amd64 --network bridge --security-opt no-new-privileges --label "org.wang.local-ci=$name" --mount "type=volume,source=$registryVolume,target=/usr/local/cargo/registry" $image sleep 7200
    if ($id -cnotmatch '^[a-f0-9]{64}$') { throw 'Expected an isolated container ID.' }
    $containerArch = Kiri exec $id uname -sm
    if ($containerArch -cne 'Linux x86_64') { throw "Expected a Linux x86_64 container: $containerArch" }
    Kiri cp $tar "$($id):/candidate.tar"
    Kiri exec $id sh -ec 'mkdir -p /work /evidence; tar -xf /candidate.tar -C /work'
    # Only locked dependency download has access to the external network.
    Kiri exec -w /work $id cargo fetch --locked --target x86_64-unknown-linux-musl
    Kiri network disconnect bridge $id
    $networks = Kiri inspect --format '{{len .NetworkSettings.Networks}}' $id
    if ($networks -cne '0') { throw 'The test container still has an external network.' }
    Kiri exec -w /work $id sh /work/scripts/kiri-ci/run.sh $Jobs $Scope
    Kiri cp "$($id):/evidence/." $evidence
    $cases = if ($Scope -ceq 'Stable') { Check-CaseIdentities $evidence } else { $null }
    $result = [ordered]@{
        format='wang-local-ci/1'; commit=$sha; platform='linux-amd64-musl'
        image_id=$image; docker_engine=$server; scope=$Scope; jobs=$Jobs
        external_network_during_tests=$false; cases=$cases
        completed_utc=[DateTime]::UtcNow.ToString('o')
    }
    $result | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$evidence/result.json" -Encoding utf8
    Write-Host "Kiri $Scope gate passed: $sha ($evidence)"
} finally {
    if ($id -cmatch '^[a-f0-9]{64}$') {
        try {
            $owner = Kiri inspect --format '{{index .Config.Labels "org.wang.local-ci"}}' $id
            if ($owner -ceq $name) {
                try {
                    if (!$result) { Kiri cp "$($id):/evidence/." $evidence }
                } finally {
                    Kiri stop -t 2 $id | Out-Null
                }
            }
        } catch { Write-Warning ("Unable to collect or stop local CI container {0}: {1}" -f $name, $_) }
    }
    Pop-Location
}
