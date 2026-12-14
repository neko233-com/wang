#requires -Version 7.4
# Rely on GitHub for branch protections. No admin override or deferred merge.
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position=0)][string]$Lanes,
    [string]$MergeSha,
    [switch]$Reviewed,
    [switch]$LanguagePassed,
    [ValidateRange(0,180)][int]$WaitMinutes = 0
)

$ErrorActionPreference = 'Stop'
$repo = 'neko233-com/wang'
$base = 'main'
$required = 'Check (windows-latest)', 'Check (ubuntu-latest)', 'Check (macos-latest)'
$env:GH_PROMPT_DISABLED = '1'
$env:GIT_TERMINAL_PROMPT = '0'

function GitLine([string[]]$Arguments) {
    $line = & git @Arguments
    if ($LASTEXITCODE -ne 0) { throw "git $($Arguments[0]) failed" }
    return ($line -join "`n").Trim()
}

function Api([string]$Path, [string]$Method='GET', [hashtable]$Data) {
    $argv = @('api','--hostname','github.com','--method',$Method,$Path)
    if ($Data) {
        $raw = $Data | ConvertTo-Json -Compress | & gh @argv --input -
    } else {
        $raw = & gh @argv
    }
    if ($LASTEXITCODE -ne 0) { throw "GitHub $Method $Path failed" }
    return ($raw | ConvertFrom-Json)
}

function Assert-Pins([string]$Branch, [string]$Sha, [string]$BaseSha) {
    $ref = [uri]::EscapeDataString($Branch)
    if ((GitLine @('rev-parse','--verify',"refs/heads/$Branch^{commit}")) -cne $Sha -or
        (Api "repos/$repo/branches/$ref").commit.sha -cne $Sha) {
        throw "Local or remote head moved: $Branch"
    }
    if ((Api "repos/$repo/branches/$base").commit.sha -cne $BaseSha) {
        throw "main moved; update $Branch and repeat review and language gates"
    }
    & git merge-base --is-ancestor $BaseSha $Sha
    if ($LASTEXITCODE -ne 0 -or $Sha -ceq $BaseSha) {
        throw "Fetch and incorporate main $BaseSha into $Branch, then publish the updated feature"
    }
}

function Read-Pull([int]$Number, [string]$Branch, [string]$Sha, [string]$BaseSha, [string]$Login) {
    $pr = Api "repos/$repo/pulls/$Number"
    if ($pr.number -ne $Number -or $pr.state -ne 'open' -or $pr.draft -ne $false -or
        $pr.user.login -ne $Login -or $pr.head.repo.full_name -ne $repo -or
        $pr.base.repo.full_name -ne $repo -or $pr.head.ref -cne $Branch -or
        $pr.head.sha -cne $Sha -or $pr.base.ref -cne $base -or $pr.base.sha -cne $BaseSha) {
        throw "PR #$Number is not the selected ready-for-review main PR at $Sha"
    }
    return $pr
}

function Test-Checks([int]$Number, [string]$Branch, [string]$Sha, [string]$BaseSha) {
    $fields = 'headRefOid,baseRefOid,baseRefName,isDraft,reviewDecision,latestReviews,statusCheckRollup'
    $raw = & gh pr view $Number --repo "github.com/$repo" --json $fields
    if ($LASTEXITCODE -ne 0) { throw "Cannot read PR #$Number review state" }
    $view = $raw | ConvertFrom-Json
    if ($view.headRefOid -cne $Sha -or $view.baseRefOid -cne $BaseSha -or
        $view.baseRefName -cne $base -or $view.isDraft -ne $false -or
        'reviewDecision' -cnotin $view.PSObject.Properties.Name -or
        ($view.reviewDecision -and $view.reviewDecision -cne 'APPROVED') -or
        $null -eq $view.latestReviews -or $view.latestReviews.Count -ge 100 -or
        ($view.latestReviews | Where-Object { $_.state -in 'PENDING','CHANGES_REQUESTED' })) {
        throw "PR #$Number changed or requires review"
    }

    # Require every reported status, including non-matrix jobs, to succeed.
    # Only actual Actions check runs can fulfil the three CI job requirements.
    $checks = $view.statusCheckRollup
    if (!$checks.Count) { return $false }
    if ($checks.Count -ge 100) { throw "PR #$Number check list may be truncated" }
    $pending = $false
    $jobs = @{}
    $runId = $null
    foreach ($check in $checks) {
        if ($check.__typename -ceq 'StatusContext') {
            if ($check.state -ceq 'PENDING') { $pending = $true; continue }
            if ($check.state -cne 'SUCCESS') { throw "Status $($check.context) is $($check.state)" }
            continue
        }
        if ($check.__typename -cne 'CheckRun') { throw 'Unknown check type' }
        if ($check.status -cin 'QUEUED','PENDING','IN_PROGRESS','REQUESTED','WAITING') {
            $pending = $true
            continue
        }
        if ($check.status -cne 'COMPLETED' -or $check.conclusion -cne 'SUCCESS') {
            throw "Check $($check.name) is $($check.status)/$($check.conclusion)"
        }
        if ($check.name -cnotin $required) { continue }
        if ($jobs.ContainsKey($check.name) -or
            $check.detailsUrl -cnotmatch "^https://github\.com/$repo/actions/runs/([0-9]+)/job/([0-9]+)(?:[?#].*)?$") {
            throw "Duplicate or untrusted check $($check.name)"
        }
        if ($runId -and $runId -cne $Matches[1]) { throw 'CI matrix spans different runs' }
        $runId = $Matches[1]
        $jobs[$check.name] = $Matches[2]
    }
    if ($pending -or $jobs.Count -ne $required.Count) { return $false }

    # A similarly named check (or a push run on the same commit) is not PR CI.
    $run = Api "repos/$repo/actions/runs/$runId"
    if ($run.path -cne '.github/workflows/ci.yml' -or $run.event -cne 'pull_request' -or
        $run.head_repository.full_name -ne $repo -or $run.head_branch -cne $Branch -or
        $run.head_sha -cne $Sha -or $run.pull_requests.number -notcontains $Number) {
        throw "CI run $runId does not belong to this PR head"
    }
    if ($run.status -ne 'completed') { return $false }
    if ($run.conclusion -ne 'success') { throw "CI run $runId did not succeed" }
    $actual = Api "repos/$repo/actions/runs/$runId/jobs?filter=latest&per_page=100"
    if (!$actual.total_count -or $actual.total_count -ne $actual.jobs.Count) {
        throw "Missing or incomplete CI job list for $runId"
    }
    foreach ($job in $actual.jobs) {
        if ($job.status -ne 'completed' -or $job.conclusion -ne 'success') {
            throw "Unsuccessful CI job: $($job.name)"
        }
    }
    foreach ($name in $required) {
        $job = @($actual.jobs | Where-Object { $_.name -ceq $name })
        if ($job.Count -ne 1 -or [string]$job[0].id -cne $jobs[$name]) {
            throw "Missing, stale or unsuccessful CI job: $name"
        }
    }
    return $true
}

function Assert-Review($Pull) {
    if ($null -eq $Pull.requested_reviewers -or $null -eq $Pull.requested_teams -or
        $Pull.requested_reviewers.Count -or $Pull.requested_teams.Count) {
        throw "PR #$($Pull.number) has outstanding review requests or missing review data"
    }
    if ($Pull.mergeable -eq $false -or $Pull.mergeable_state -in 'dirty','behind','draft') {
        throw "PR #$($Pull.number) is $($Pull.mergeable_state); left open"
    }
}

function Integrate([string]$Branch, [string]$Sha, [string]$BaseSha, [string]$Login) {
    $ref = [uri]::EscapeDataString($Branch)
    $query = "base=$base&head=neko233-com%3A$ref"
    $prs = @(Api "repos/$repo/pulls?state=open&$query" | Where-Object { $null -ne $_ })
    if ($prs.Count -gt 1) { throw "Ambiguous PR for $Branch" }
    if (!$prs.Count) {
        $merged = @(Api "repos/$repo/pulls?state=closed&$query" | Where-Object {
            $_.merged_at -and $_.head.sha -ceq $Sha -and $_.head.repo.full_name -eq $repo -and
            $_.head.ref -ceq $Branch -and $_.base.ref -ceq $base -and $_.user.login -eq $Login
        })
        if ($merged.Count) {
            Write-Output "already merged $($merged[0].html_url) $($merged[0].merge_commit_sha)"
            return
        }
    }
    Assert-Pins $Branch $Sha $BaseSha
    $title = GitLine @('show','-s','--format=%s',$Sha)
    if ($title -cnotmatch '^(feat|fix|docs|spec|test|chore)(\([^)]+\))?: .+') {
        throw "Expected a Conventional Commit subject for $Branch"
    }
    if (!$prs.Count) {
        $message = "功能分支：$Branch`n创建时提交：$Sha`n基线：main @ $BaseSha`n`n合入前需完成本地语言门禁、审查及三平台 CI。"
        $created = Api "repos/$repo/pulls" POST @{title=$title;body=$message;head=$Branch;base=$base;draft=$false}
        $number = $created.number
    } else { $number = $prs[0].number }
    if (!$number) { throw "Missing PR number for $Branch" }
    $pr = Read-Pull $number $Branch $Sha $BaseSha $Login
    Write-Output "PR $($pr.html_url) source=$Sha base=$BaseSha"
    if (!$MergeSha) { return }

    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($true) {
        Assert-Review $pr
        $ready = Test-Checks $number $Branch $Sha $BaseSha
        if ($ready -and $pr.mergeable -eq $true -and $pr.mergeable_state -ceq 'clean') { break }
        $remaining = 60 * $WaitMinutes - $timer.Elapsed.TotalSeconds
        if ($remaining -le 0) { throw "PR #$number is not ready; re-run to resume after review and CI" }
        Start-Sleep -Seconds ([math]::Min(30.0, $remaining))
        $pr = Read-Pull $number $Branch $Sha $BaseSha $Login
    }

    # Re-read both branch tips and the PR. The REST merge precondition pins
    # the head, not the base; strict server-side branch protection still applies.
    Assert-Pins $Branch $Sha $BaseSha
    $pr = Read-Pull $number $Branch $Sha $BaseSha $Login
    Assert-Review $pr
    if ($pr.mergeable -ne $true -or $pr.mergeable_state -cne 'clean') {
        throw "PR #$number is no longer clean"
    }
    $result = Api "repos/$repo/pulls/$number/merge" PUT @{
        sha=$Sha; merge_method='merge'; commit_title="$title (#$number)"
        commit_message="Reviewed feature $Branch @ $Sha against main @ $BaseSha."
    }
    if ($result.merged -ne $true -or $result.sha -cnotmatch '^[0-9a-f]{40}$') {
        throw "PR #$number merge was not confirmed; inspect GitHub before retrying"
    }
    Write-Output "merged $($pr.html_url) $($result.sha)"
}

Push-Location (Split-Path $PSScriptRoot)
try {
    $origin = GitLine @('remote','get-url','origin')
    if ($origin -notmatch '^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)neko233-com/wang(\.git)?/?$') {
        throw 'Expected the Wang GitHub repository as origin'
    }
    $pins = [ordered]@{}
    foreach ($name in $Lanes.Split(',')) {
        $name = $name.Trim()
        if ($name -cnotmatch '^feat/[a-z0-9][a-z0-9-]*$' -or $pins.Contains($name)) {
            throw "Not an independent feature lane: $name"
        }
        $pin = GitLine @('rev-parse','--verify',"refs/heads/$name^{commit}")
        if ($pin -cnotmatch '^[0-9a-f]{40}$') { throw "Missing SHA for $name" }
        $pins[$name] = $pin
    }
    if ($MergeSha) {
        if ($pins.Count -ne 1 -or $MergeSha -cne $pin -or !$Reviewed -or !$LanguagePassed) {
            throw 'Merge requires one lane, its exact SHA, -Reviewed and -LanguagePassed'
        }
    } elseif ($Reviewed -or $LanguagePassed -or $WaitMinutes) {
        throw 'Supply -MergeSha for a reviewed merge; otherwise omit merge options'
    }
    $login = (Api 'user').login
    if (!$login) { throw 'No GitHub identity' }
    $baseSha = (Api "repos/$repo/branches/$base").commit.sha
    if ($baseSha -cnotmatch '^[0-9a-f]{40}$') { throw 'Missing main SHA' }
    foreach ($name in $pins.Keys) { Integrate $name $pins[$name] $baseSha $login }
} finally {
    Pop-Location
}
