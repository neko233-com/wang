#requires -Version 7.4
# Only the explicitly selected, locally pinned Wang staging lanes. No admin override.
[CmdletBinding()]
param([Parameter(Mandatory, Position=0)][string]$Lanes)

$ErrorActionPreference = 'Stop'
$repo = 'neko233-com/wang'
$base = 'feat/integration'
$marker = '<!-- wang:feature-integration:v1 -->'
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

function Integrate([string]$Branch, [string]$Sha, [string]$Login) {
    $ref = [uri]::EscapeDataString($Branch)
    $remote = Api "repos/$repo/branches/$ref"
    if ($remote.commit.sha -cne $Sha) { throw "Remote moved: $Branch; refusing to integrate" }
    $title = GitLine @('show','-s','--format=%s',$Sha)
    $body = GitLine @('show','-s','--format=%b',$Sha)
    if ($title -cnotmatch '^(feat|fix|docs|spec|test|chore)(\([^)]+\))?: .+' -or
        !$body.Contains('已写待验') -or !$body.Contains('[skip ci]')) {
        throw "$Branch is not a Wang staging snapshot"
    }
    $prs = @(Api "repos/$repo/pulls?state=open&base=feat%2Fintegration&head=neko233-com%3A$ref" |
        Where-Object { $null -ne $_ })
    if ($prs.Count -gt 1) { throw "Ambiguous PR for $Branch" }
    if (!$prs.Count) {
        $merged = @(Api "repos/$repo/pulls?state=closed&base=feat%2Fintegration&head=neko233-com%3A$ref" |
            Where-Object { $_.merged_at -and $_.head.sha -ceq $Sha -and $_.user.login -eq $Login })
        if ($merged.Count) {
            Write-Output "already merged $($merged[0].html_url) $($merged[0].merge_commit_sha)"
            return
        }
        $message = "$marker`n`n$body`n`n来源：$Branch @ $Sha`n仅集成未验快照，不合入 main，不发布。"
        $pr = Api "repos/$repo/pulls" POST @{title=$title;body=$message;head=$Branch;base=$base;draft=$false}
    } else { $pr = $prs[0] }
    $number = $pr.number
    Write-Output "PR $($pr.html_url) source=$Sha"
    # GitHub computes mergeability asynchronously. Only wait for a known PR.
    for ($attempt=0; $attempt -lt 12; $attempt++) {
        $pr = Api "repos/$repo/pulls/$number"
        if ($pr.draft -or $pr.state -ne 'open' -or $pr.user.login -ne $Login -or
            $pr.head.repo.full_name -ne $repo -or $pr.head.ref -cne $Branch -or
            $pr.head.sha -cne $Sha -or $pr.base.ref -cne $base -or
            !$pr.body.StartsWith($marker) -or $pr.requested_reviewers.Count -or $pr.requested_teams.Count) {
            throw "PR #$number owner, targets, review requests or scope changed"
        }
        if ($null -ne $pr.mergeable -and $pr.mergeable_state -ne 'unknown') { break }
        Start-Sleep -Seconds 1
    }
    if (!$pr.mergeable -or $pr.mergeable_state -ne 'clean') {
        throw "PR #$number is $($pr.mergeable_state); left open"
    }
    $view = & gh pr view $number --repo "github.com/$repo" --json headRefOid,baseRefName,isDraft,reviewDecision,latestReviews,statusCheckRollup
    if ($LASTEXITCODE -ne 0) { throw "Cannot read PR #$number review state" }
    $review = $view | ConvertFrom-Json
    if ($review.headRefOid -cne $Sha -or $review.baseRefName -cne $base -or $review.isDraft -or
        $review.reviewDecision -in 'CHANGES_REQUESTED','REVIEW_REQUIRED' -or
        $review.latestReviews.state -contains 'CHANGES_REQUESTED') {
        throw "PR #$number needs review or changed"
    }
    foreach ($check in $review.statusCheckRollup) {
        if ($check.state -eq 'SUCCESS') { continue }
        if ($check.status -eq 'COMPLETED' -and $check.conclusion -in 'SUCCESS','NEUTRAL','SKIPPED') { continue }
        throw "PR #$number has incomplete or unsuccessful checks"
    }
    $result = Api "repos/$repo/pulls/$number/merge" PUT @{
        sha=$Sha; merge_method='merge'; commit_title="$title (#$number)"
        commit_message="已写待验。仅集成 $Branch @ $Sha；保留集中验收。"
    }
    if (!$result.merged -or !$result.sha) { throw "PR #$number was not merged" }
    Write-Output "merged $($pr.html_url) $($result.sha)"
}

Push-Location (Split-Path $PSScriptRoot)
try {
    $pins = [ordered]@{}
    foreach ($name in $Lanes.Split(',')) {
        $name = $name.Trim()
        if ($name -cnotmatch '^feat/[a-z0-9][a-z0-9-]*$' -or $name -eq $base -or $pins.Contains($name)) {
            throw "Not an independent feature lane: $name"
        }
        $pins[$name] = GitLine @('rev-parse','--verify',"refs/heads/$name^{commit}")
    }
    $login = (Api 'user').login
    if (!$login) { throw 'No GitHub identity' }
    foreach ($name in $pins.Keys) { Integrate $name $pins[$name] $login }
} finally {
    Pop-Location
}
