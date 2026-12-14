#requires -Version 7.4
# Prepare pinned PRs only. Main validation is local; merging remains explicit.
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position=0)][string]$Lanes
)

$ErrorActionPreference = 'Stop'
$repo = 'neko233-com/wang'
$base = 'main'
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
        $message = "功能分支：$Branch`n创建时提交：$Sha`n基线：main @ $BaseSha`n`n合入前审查精确 SHA，并记录本机 Windows/Kiri 稳定门禁；其他平台按受影响范围补验。"
        $created = Api "repos/$repo/pulls" POST @{title=$title;body=$message;head=$Branch;base=$base;draft=$false}
        $number = $created.number
    } else { $number = $prs[0].number }
    if (!$number) { throw "Missing PR number for $Branch" }
    $pr = Read-Pull $number $Branch $Sha $BaseSha $Login
    Write-Output "PR $($pr.html_url) source=$Sha base=$BaseSha"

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
    $login = (Api 'user').login
    if (!$login) { throw 'No GitHub identity' }
    $baseSha = (Api "repos/$repo/branches/$base").commit.sha
    if ($baseSha -cnotmatch '^[0-9a-f]{40}$') { throw 'Missing main SHA' }
    foreach ($name in $pins.Keys) { Integrate $name $pins[$name] $baseSha $login }
} finally {
    Pop-Location
}
