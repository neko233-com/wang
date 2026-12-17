#requires -Version 7.5
<#
.SYNOPSIS
Plan a narrow Windows developer test batch. Never builds, runs tests, checks out
a commit, reads a previous result as a pass, or invokes the release gate.
.EXAMPLE
./scripts/plan-windows-dev-tests.ps1 -Baseline <40-hex> -Candidate <40-hex>
.EXAMPLE
./scripts/plan-windows-dev-tests.ps1 -ChangedPath crates/wang-cli/src/refactor.rs -ForceGroup find-usages
#>
[CmdletBinding(DefaultParameterSetName = 'Commits')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Commits')][string]$Baseline,
    [Parameter(Mandatory, ParameterSetName = 'Commits')][string]$Candidate,
    [Parameter(Mandatory, ParameterSetName = 'Paths')][Alias('Paths')][string[]]$ChangedPath,
    [string[]]$ForceGroup = @(),
    [string]$RepoRoot = (Split-Path -Parent $PSScriptRoot),
    [string]$GitExecutable
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function GitRead([string[]]$Argv) {
    $start = [Diagnostics.ProcessStartInfo]::new()
    $start.FileName = $GitExecutable
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    foreach ($arg in @('--no-optional-locks', '-C', $RepoRoot, '-c', 'core.fsmonitor=false',
            '-c', 'core.untrackedCache=false', '-c', 'core.quotePath=true', '-c', 'submodule.recurse=false') + $Argv) {
        $start.ArgumentList.Add($arg)
    }
    foreach ($key in 'GIT_DIR','GIT_COMMON_DIR','GIT_WORK_TREE','GIT_INDEX_FILE','GIT_OBJECT_DIRECTORY',
            'GIT_ALTERNATE_OBJECT_DIRECTORIES','GIT_CONFIG_COUNT','GIT_CONFIG_PARAMETERS','GIT_EXTERNAL_DIFF') {
        [void]$start.Environment.Remove($key)
    }
    $start.Environment['GIT_TERMINAL_PROMPT'] = '0'
    $start.Environment['GIT_ALLOW_PROTOCOL'] = ''
    $start.Environment['GIT_NO_LAZY_FETCH'] = '1'
    $start.Environment['GIT_NO_REPLACE_OBJECTS'] = '1'
    $proc = [Diagnostics.Process]::new()
    $proc.StartInfo = $start
    $launched = $false
    $pipes = @()
    try {
        if (!$proc.Start()) { throw 'Could not start local Git.' }
        $launched = $true
        $proc.StandardInput.Close()
        $pipes = @(
            @{ Stream=$proc.StandardOutput.BaseStream; Bytes=[IO.MemoryStream]::new(); Buffer=[byte[]]::new(4096); Limit=524288; Task=$null; Done=$false },
            @{ Stream=$proc.StandardError.BaseStream; Bytes=[IO.MemoryStream]::new(); Buffer=[byte[]]::new(4096); Limit=32768; Task=$null; Done=$false }
        )
        foreach ($pipe in $pipes) { $pipe.Task = $pipe.Stream.ReadAsync($pipe.Buffer, 0, $pipe.Buffer.Length) }
        $watch = [Diagnostics.Stopwatch]::StartNew()
        while (!$proc.HasExited -or !$pipes[0].Done -or !$pipes[1].Done) {
            if ($watch.ElapsedMilliseconds -ge 10000) { throw 'Local Git planning deadline exceeded.' }
            foreach ($pipe in $pipes) {
                if ($pipe.Done -or !$pipe.Task.IsCompleted) { continue }
                $n = $pipe.Task.GetAwaiter().GetResult()
                if ($n -eq 0) { $pipe.Done = $true; continue }
                if ($pipe.Bytes.Length + $n -gt $pipe.Limit) { throw 'Local Git planning output exceeds its bound.' }
                $pipe.Bytes.Write($pipe.Buffer, 0, $n)
                $pipe.Task = $pipe.Stream.ReadAsync($pipe.Buffer, 0, $pipe.Buffer.Length)
            }
            if (!$proc.HasExited -or !$pipes[0].Done -or !$pipes[1].Done) { Start-Sleep -Milliseconds 5 }
        }
        if ($proc.ExitCode -ne 0 -or $pipes[1].Bytes.Length -ne 0) {
            throw "Local Git proof failed for $($Argv[0]); no plan accepted."
        }
        return [Text.UTF8Encoding]::new($false, $true).GetString($pipes[0].Bytes.ToArray())
    } finally {
        try {
            if ($launched -and !$proc.HasExited) {
                try { $proc.Kill($true) } catch { if (!$proc.HasExited) { throw } }
                if (!$proc.WaitForExit(2000)) { throw 'Could not retire the owned local Git planner process.' }
            }
        } finally {
            foreach ($pipe in $pipes) { $pipe.Bytes.Dispose() }
            $proc.Dispose()
        }
    }
}

function SafePath([string]$Path) {
    if ($Path.Length -gt 240 -or $Path -cnotmatch '\A[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*\z') { return $false }
    foreach ($part in $Path.Split('/')) {
        if ($part -in @('.', '..', '.git') -or $part.EndsWith('.') -or
            $part -match '\A(?:con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|\z)') { return $false }
    }
    return $true
}

function GitlinkIsEmpty([string]$Relative) {
    if (!(SafePath $Relative)) { return $false }
    $path = $RepoRoot
    foreach ($part in $Relative.Split('/')) {
        $path = [IO.Path]::Combine($path, $part)
        try { $attrs = [IO.File]::GetAttributes($path) }
        catch {
            $why = $_.Exception.GetBaseException()
            if ($why -is [IO.FileNotFoundException] -or $why -is [IO.DirectoryNotFoundException]) { return $true }
            return $false
        }
        if (!$attrs.HasFlag([IO.FileAttributes]::Directory) -or $attrs.HasFlag([IO.FileAttributes]::ReparsePoint)) {
            return $false
        }
    }
    try {
        $entries = [IO.Directory]::EnumerateFileSystemEntries($path).GetEnumerator()
        try { return !$entries.MoveNext() }
        finally { $entries.Dispose() }
    } catch { return $false }
}

function TestCase([string]$Target, [string]$Selector, [string]$Runner, [bool]$Ignored = $false) {
    [ordered]@{ package='wang-cli'; target=$Target; selector=$Selector; mode='exact'; runner=$Runner; ignored=$Ignored }
}

# Intentionally small reviewed table. A shared compiler/loader/manifest change
# may suggest these cases but never purports to close its dependency graph.
$groups = [ordered]@{
    'rename' = @(TestCase 'test:refactor_rename' 'checked_rename_plan_keeps_aliases_and_unrelated_bindings_across_raw_byte_files' 'owned-cli')
    'find-usages' = @(TestCase 'test:refactor_usages' 'checked_find_usages_prepares_fixed_token_ranges_without_planning_edits' 'owned-cli')
    'local-workspace' = @(
        TestCase 'test:internal_package_workspace' 'same_checkout_declared_siblings_work_offline_in_stock_check_run_and_native' 'owned-cli'
        TestCase 'bin:wang' 'workspace_plan::tests::declared_workspace_plan_reports_ready_batches_without_loading_or_writing_projects' 'provisioned-workspace' $true
    )
    'installed-git' = @(
        TestCase 'test:git_update_ref' 'installed_git_member_graph_imports_root_two_packages_and_declared_child_offline' 'provisioned-git' $true
        TestCase 'test:git_update_ref' 'rootless_git_member_install_stages_exact_named_source_before_read_only_use' 'provisioned-git' $true
    )
}
$selected = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
$forced = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
foreach ($id in $ForceGroup) {
    if (@($groups.Keys) -cnotcontains $id) { throw "Unknown exact force group: $id" }
    [void]$selected.Add($id)
    [void]$forced.Add($id)
}

$rows = [Collections.Generic.SortedDictionary[string,object]]::new([StringComparer]::Ordinal)
$review = [Collections.Generic.List[string]]::new()
$spec = [Collections.Generic.SortedDictionary[string,object]]::new([StringComparer]::Ordinal)
$tree = $null
$head = $null
$official = $null
$dirty = $null
$advisory = $PSCmdlet.ParameterSetName -eq 'Paths'

if ($advisory) {
    if ($ChangedPath.Count -gt 128) { throw 'At most 128 asserted paths are accepted.' }
    foreach ($path in $ChangedPath) {
        if (!(SafePath $path) -or $rows.ContainsKey($path)) { throw 'ChangedPath needs unique exact repository-relative ASCII paths.' }
        $rows.Add($path, [ordered]@{path=$path; status='asserted'; ordinary=$true})
    }
} else {
    foreach ($commit in $Baseline,$Candidate) {
        if ($commit -cnotmatch '\A[0-9a-f]{40}\z') { throw 'Baseline and Candidate need exact lowercase 40-character commit IDs.' }
    }
    $RepoRoot = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($RepoRoot))
    if (!$GitExecutable) {
        $name = if ($IsWindows) { 'git.exe' } else { 'git' }
        $GitExecutable = (Get-Command $name -CommandType Application | Select-Object -First 1).Source
    }
    if (![IO.Path]::IsPathFullyQualified($GitExecutable) -or !(Test-Path -LiteralPath $GitExecutable -PathType Leaf)) {
        throw 'Expected an exact local Git executable or one available on PATH.'
    }
    $top = (GitRead @('rev-parse','--show-toplevel')).TrimEnd([char[]]@([char]13, [char]10))
    if (![IO.Path]::IsPathFullyQualified($top) -or
        [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetFullPath($top)) -cne $RepoRoot) {
        throw 'RepoRoot must exactly identify the local worktree top level.'
    }
    if ((GitRead @('rev-parse','--verify',"$Baseline^{commit}")).Trim() -cne $Baseline -or
        (GitRead @('rev-parse','--verify',"$Candidate^{commit}")).Trim() -cne $Candidate) {
        throw 'Baseline or Candidate does not resolve to its exact commit.'
    }
    $tree = (GitRead @('rev-parse','--verify',"$Candidate^{tree}")).Trim()
    if ($tree -cnotmatch '\A[0-9a-f]{40}\z' -or
        (GitRead @('merge-base',$Baseline,$Candidate)).Trim() -cne $Baseline) {
        throw 'Candidate must descend from the explicit baseline.'
    }
    # The local origin/main tracking ref is a comparison anchor, not a
    # remote freshness or release receipt. Never fetch to fill it in.
    try {
        $official = (GitRead @('rev-parse','--verify','refs/remotes/origin/main^{commit}')).Trim()
    } catch {
        $review.Add('Local origin/main could not be proved; this range is review-only. No network was used.')
    }
    if ($null -ne $official -and $official -cne $Baseline) {
        $review.Add('Baseline is not the local origin/main tracking commit; this range is review-only.')
    }
    $head = (GitRead @('rev-parse','--verify','HEAD')).Trim()
    # Never ask status to open a nested repository. Independently compare the
    # index against HEAD, then check only known Gitlink directory envelopes.
    $staged = GitRead @('diff','--cached','--name-only','--no-relative','--no-renames',
        '--no-ext-diff','--no-textconv','--ignore-submodules=none','HEAD','--')
    $worktree = GitRead @('status','--porcelain=v1','--untracked-files=normal','--ignore-submodules=all')
    $dirty = $staged.Length -ne 0 -or $worktree.Length -ne 0
    if ($head -ceq $Candidate) {
        $inventory = GitRead @('ls-tree','-r','--full-tree','--format=%(objectmode)%x09%(path)',$Candidate)
        foreach ($entry in ($inventory -split '\r?\n')) {
            if (!$entry.StartsWith("160000" + [char]9, [StringComparison]::Ordinal)) { continue }
            $gitlink = $entry.Substring(7)
            if (!(GitlinkIsEmpty $gitlink)) {
                $dirty = $true
                if (!(SafePath $gitlink)) { $gitlink = '<unreviewed path>' }
                $review.Add("Initialized or unproved Gitlink requires separate review: $gitlink")
            }
        }
    }
    if ($dirty) { $review.Add('The current worktree is dirty or not fully proved; committed changes below exclude unfinished work. Use -ChangedPath for an advisory draft.') }
    if ($head -cne $Candidate) { $review.Add('The current worktree HEAD is not Candidate; do not run these selections against the current checkout.') }

    $raw = GitRead @('diff','--raw','--no-abbrev','--no-relative','--no-ext-diff','--no-textconv','--no-renames','--ignore-submodules=none',$Baseline,$Candidate,'--')
    foreach ($line in ($raw -split '\r?\n')) {
        if (!$line) { continue }
        if ($rows.Count -ge 128) { throw 'Changed path budget exceeded; assign a reviewed batch explicitly.' }
        if ($line -cnotmatch '\A:([0-7]{6}) ([0-7]{6}) [0-9a-f]{40} [0-9a-f]{40} ([A-Z]+)\t(.+)\z') {
            throw 'Unexpected local Git raw diff; cannot establish exact source paths.'
        }
        $oldMode, $newMode, $status, $path = $Matches[1], $Matches[2], $Matches[3], $Matches[4]
        if (!(SafePath $path) -or $rows.ContainsKey($path)) { throw 'Unreviewed or repeated path in local Git diff.' }
        $ordinary = ("$status/$oldMode/$newMode" -cin @('A/000000/100644','M/100644/100644','D/100644/000000'))
        $rows.Add($path, [ordered]@{path=$path; status=$status; ordinary=$ordinary})
    }
}

foreach ($row in $rows.Values) {
    $path = $row.path
    if (!$row.ordinary) { $review.Add("Unreviewed Git mode or change kind: $path"); continue }
    if ($row.status -ceq 'D') { $review.Add("Removed input needs explicit review: $path"); continue }
    if ($path -cin @('PLAN.md','EVIDENCE.md')) {
        if ($row.status -cnotin @('M','asserted')) { $review.Add("New metadata file needs review: $path") }
        continue
    }
    if ($path -cmatch '\Aopenspec/changes/archive(?:/|\z)') {
        $review.Add("Archived OpenSpec input is not a live change: $path")
        continue
    }
    if ($path -cmatch '\Aopenspec/(changes|specs)/([a-z0-9-]+)/.+\z') {
        $kind, $key = $Matches[1], $Matches[2]
        $type = if ($kind -ceq 'changes') { 'change' } else { 'spec' }
        $spec["$type/$key"] = [ordered]@{type=$type; id=$key; strict=$true}
        continue
    }
    switch -CaseSensitive -Regex ($path) {
        '\Acrates/wang-cli/tests/refactor_rename\.rs\z' { [void]$selected.Add('rename'); continue }
        '\Acrates/wang-cli/tests/refactor_usages\.rs\z' { [void]$selected.Add('find-usages'); continue }
        '\A(?:crates/wang-cli/src/refactor\.rs|crates/wang-core/src/editor/refactor\.rs|docs/editor-plugins\.md)\z' {
            [void]$selected.Add('rename'); [void]$selected.Add('find-usages'); continue
        }
        '\A(?:crates/wang-cli/tests/internal_package_workspace\.rs|crates/wang-cli/src/workspace_plan\.rs|crates/wang-core/src/project/local_plan\.rs|tests/fixtures/internal-package-workspace/.+|docs/project\.md)\z' {
            [void]$selected.Add('local-workspace'); continue
        }
        '\A(?:crates/wang-cli/tests/git_update_ref\.rs|crates/wang-core/src/manifest/install(?:\.rs|/stage\.rs))\z' {
            [void]$selected.Add('installed-git')
            if ($path -ceq 'crates/wang-cli/tests/git_update_ref.rs') { $review.Add("Shared Git integration target has additional selectors to review: $path") }
            continue
        }
        default { $review.Add("No complete reviewed development route: $path") }
    }
}

$tests = @(foreach ($id in $groups.Keys) {
    if ($selected.Contains($id)) { [ordered]@{id=$id; forced=$forced.Contains($id); tests=$groups[$id]} }
})
$status = if ($review.Count) { 'requires-review' }
    elseif ($advisory) { 'advisory' }
    elseif ($tests.Count -or $spec.Count) { 'targeted' }
    elseif ($rows.Count) { 'metadata-only' }
    else { 'no-change' }

# Advisory only: same Cargo role and custody share one suggested no-run build.
# The current exact table uses the default test profile and default features.
$buildTargets = [Collections.Generic.SortedDictionary[string,object]]::new([StringComparer]::Ordinal)
foreach ($group in $tests) {
    foreach ($test in $group.tests) {
        if ($test.target -cnotmatch '\A(test|bin):([A-Za-z0-9_-]+)\z') {
            throw 'The reviewed test table has an unexpected Cargo target.'
        }
        $kind, $name = $Matches[1], $Matches[2]
        $profile = 'cargo-test-default'
        $defaultFeatures = $true
        $features = @()
        $key = ($test.package, $kind, $name, $profile, $defaultFeatures, ($features -join ','), $test.runner) -join '|'
        if (!$buildTargets.ContainsKey($key)) {
            $buildTargets.Add($key, [ordered]@{
                package=$test.package; kind=$kind; name=$name; profile=$profile
                default_features=$defaultFeatures; features=$features; custody=$test.runner
                selectors=[Collections.Generic.List[object]]::new()
            })
        }
        $buildTargets[$key].selectors.Add([ordered]@{
            group=$group.id; mode=$test.mode; selector=$test.selector; ignored=$test.ignored
        })
    }
}

[ordered]@{
    format='wang-windows-dev-plan/1'; status=$status; source=if ($advisory) { 'asserted-paths' } else { 'committed-delta' }
    baseline=$Baseline; candidate=$Candidate; tree=$tree; local_origin_main=$official
    worktree_head=$head; worktree_dirty=$dirty
    changed=@($rows.Values); groups=$tests; openspec=@($spec.Values); review=$review.ToArray()
    build_targets=@($buildTargets.Values)
    execution='not-run'; release_evidence=$false
} | ConvertTo-Json -Depth 9
if ($review.Count) { exit 2 }
