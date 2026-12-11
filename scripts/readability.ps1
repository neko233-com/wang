<#
.SYNOPSIS
  Wang 代码可读性度量（幂等，只读不写源码）。

.DESCRIPTION
  统计 .wang 源文件的行数、缩进层级、token 密度、圈复杂度、函数长度与参数个数。
  违规判定依据 docs/readability.md 的硬规则：
    R1 单函数 <= 60 行
    R2 函数体最大嵌套 <= 3（按控制流语句相对函数体的缩进层级算）
    R3 参数个数 <= 5
  提示级（不计违规）：R4 每行 token > 12 的文件数
  退出码：0 = 无违规；1 = 有违规（便于挂门禁）。

.PARAMETER Path
  待统计目录。默认 BlackEngine 的 src/。
.PARAMETER Top
  明细表最多列出多少条最差函数，默认 10。
.PARAMETER All
  列出全部函数明细。
#>
[CmdletBinding()]
param(
    [string]$Path = "C:\Users\14170\Desktop\Code\neko233-Projects\BlackEngine\src",
    [int]$Top = 10,
    [switch]$All
)

$ErrorActionPreference = 'Stop'

$LimitFuncLines  = 60
$LimitNestDepth  = 3
$LimitParamCount = 5
$LimitTokensLine = 12

function Get-WangFiles {
    param([string]$Root)
    if (-not (Test-Path -LiteralPath $Root)) { throw "path not found: $Root" }
    Get-ChildItem -LiteralPath $Root -Recurse -File -Filter *.wang |
        Where-Object { $_.FullName -notmatch '\\build\\|\\dist\\|\\target\\|\\node_modules\\|\\\.git\\' } |
        Sort-Object FullName
}

# 去掉字符串内容与行注释，避免关键字误计
function Get-CodeOnly {
    param([string]$Line)
    $s = $Line
    $s = [regex]::Replace($s, '"[^"]*"', 'S')
    $s = [regex]::Replace($s, "'[^']*'", 'S')
    $idx = $s.IndexOf('//')
    if ($idx -ge 0) { $s = $s.Substring(0, $idx) }
    return $s
}

function Get-IndentLevel {
    param([string]$Line)
    $n = 0
    foreach ($ch in $Line.ToCharArray()) {
        if ($ch -eq ' ') { $n++ }
        elseif ($ch -eq "`t") { $n += 4 }
        else { break }
    }
    return [int][math]::Floor($n / 4)
}

function Get-ParamCount {
    param([string]$Raw)
    $s = $Raw.Trim()
    if ($s.Length -eq 0) { return 0 }
    $n = 1; $depth = 0
    foreach ($ch in $s.ToCharArray()) {
        if ($ch -eq '(' -or $ch -eq '[' -or $ch -eq '{') { $depth++ }
        elseif ($ch -eq ')' -or $ch -eq ']' -or $ch -eq '}') { $depth-- }
        elseif ($ch -eq ',' -and $depth -eq 0) { $n++ }
    }
    return $n
}

$fileStats = New-Object System.Collections.ArrayList
$funcStats = New-Object System.Collections.ArrayList

foreach ($file in (Get-WangFiles -Root $Path)) {
    $raw = Get-Content -LiteralPath $file.FullName -Encoding utf8
    $lineNo = 0
    $codeLines = 0
    $tokenTotal = 0
    $tokenLines = 0
    $maxIndent = 0

    $cur = $null
    $openBraces = 0
    $sawBrace = $false
    $fnIndent = 0

    foreach ($line in $raw) {
        $lineNo = $lineNo + 1
        $code = Get-CodeOnly -Line $line
        $trim = $code.Trim()

        if ($trim.Length -gt 0) {
            $codeLines = $codeLines + 1
            $ind = Get-IndentLevel -Line $code
            if ($ind -gt $maxIndent) { $maxIndent = $ind }
            $tokens = ($trim -split '\s+').Count
            $tokenTotal = $tokenTotal + $tokens
            $tokenLines = $tokenLines + 1
        }

        # 函数声明：fn name(params) ... {
        if ($null -eq $cur -and $trim -match '^fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*\((.*)') {
            $name = $Matches[1]
            $rest = $Matches[2]
            # 参数部分取到最后一个 ')'（兼容默认值里的括号）
            $close = $rest.LastIndexOf(')')
            $params = if ($close -ge 0) { $rest.Substring(0, $close) } else { $rest }

            $cur = [pscustomobject]@{
                File       = $file.Name
                Name       = $name
                StartLine  = $lineNo
                EndLine    = $lineNo
                Lines      = 0
                MaxNest    = 0
                Params     = (Get-ParamCount -Raw $params)
                Cyclomatic = 1
            }
            $openBraces = 0
            $sawBrace = $false
            $fnIndent = Get-IndentLevel -Line $code
        }

        if ($null -ne $cur) {
            $cur.EndLine = $lineNo

            # 控制流嵌套：相对函数体的缩进层级
            if ($trim -match '^(if|while|for)\b') {
                $rel = (Get-IndentLevel -Line $code) - $fnIndent
                if ($rel -gt $cur.MaxNest) { $cur.MaxNest = $rel }
                $cur.Cyclomatic = $cur.Cyclomatic + 1
            }
            if ($trim -match '\b(else\s+if|case|catch)\b') { $cur.Cyclomatic = $cur.Cyclomatic + 1 }
            if ($trim -match '&&|\|\|') { $cur.Cyclomatic = $cur.Cyclomatic + 1 }

            foreach ($ch in $code.ToCharArray()) {
                if ($ch -eq '{') { $openBraces = $openBraces + 1; $sawBrace = $true }
                elseif ($ch -eq '}') {
                    $openBraces = $openBraces - 1
                    if ($sawBrace -and $openBraces -le 0) {
                        $cur.Lines = $cur.EndLine - $cur.StartLine + 1
                        [void]$funcStats.Add($cur)
                        $cur = $null
                        $openBraces = 0
                        $sawBrace = $false
                        break
                    }
                }
            }
        }
    }

    if ($null -ne $cur) {
        $cur.Lines = $cur.EndLine - $cur.StartLine + 1
        [void]$funcStats.Add($cur)
    }

    $avgTokens = 0
    if ($tokenLines -gt 0) { $avgTokens = [math]::Round($tokenTotal / $tokenLines, 2) }

    $row = [pscustomobject]@{
        File      = $file.Name
        Path      = $file.FullName
        Lines     = $codeLines
        MaxIndent = $maxIndent
        AvgTokens = $avgTokens
        FuncCount = @($funcStats | Where-Object { $_.File -eq $file.Name }).Count
    }
    [void]$fileStats.Add($row)
}

if ($fileStats.Count -eq 0) {
    Write-Host "readability: no .wang files under $Path"
    exit 0
}

$violations = New-Object System.Collections.ArrayList
foreach ($f in $funcStats) {
    if ($f.Lines -gt $LimitFuncLines)   { [void]$violations.Add("R1 $($f.File)::$($f.Name) lines=$($f.Lines) > $LimitFuncLines") }
    if ($f.MaxNest -gt $LimitNestDepth) { [void]$violations.Add("R2 $($f.File)::$($f.Name) nest=$($f.MaxNest) > $LimitNestDepth") }
    if ($f.Params -gt $LimitParamCount) { [void]$violations.Add("R3 $($f.File)::$($f.Name) params=$($f.Params) > $LimitParamCount") }
}

$totalLines = ($fileStats | Measure-Object -Property Lines -Sum).Sum
$avgFuncLines = 0; $avgParams = 0; $avgCyclo = 0; $maxNestAll = 0; $maxFuncLines = 0
if ($funcStats.Count -gt 0) {
    $avgFuncLines = [math]::Round((($funcStats | Measure-Object -Property Lines -Average).Average), 1)
    $avgParams    = [math]::Round((($funcStats | Measure-Object -Property Params -Average).Average), 2)
    $avgCyclo     = [math]::Round((($funcStats | Measure-Object -Property Cyclomatic -Average).Average), 2)
    $maxNestAll   = ($funcStats | Measure-Object -Property MaxNest -Maximum).Maximum
    $maxFuncLines = ($funcStats | Measure-Object -Property Lines -Maximum).Maximum
}
$dense = @($fileStats | Where-Object { $_.AvgTokens -gt $LimitTokensLine })

Write-Host ""
Write-Host "== Wang readability ==" -ForegroundColor Cyan
Write-Host ("root        : {0}" -f $Path)
Write-Host ("files       : {0}" -f $fileStats.Count)
Write-Host ("code lines  : {0}" -f $totalLines)
Write-Host ("functions   : {0}" -f $funcStats.Count)
Write-Host ("avg fn lines: {0}  (limit {1})" -f $avgFuncLines, $LimitFuncLines)
Write-Host ("max fn lines: {0}" -f $maxFuncLines)
Write-Host ("avg params  : {0}  (limit {1})" -f $avgParams, $LimitParamCount)
Write-Host ("avg cyclom. : {0}" -f $avgCyclo)
Write-Host ("max nest    : {0}  (limit {1})" -f $maxNestAll, $LimitNestDepth)
Write-Host ("token dense : {0} file(s) over {1} tokens/line" -f $dense.Count, $LimitTokensLine)

Write-Host ""
Write-Host "-- worst functions by length --" -ForegroundColor Cyan
$ordered = if ($All) { $funcStats } else { $funcStats | Sort-Object -Property Lines -Descending | Select-Object -First $Top }
$ordered | ForEach-Object {
    "{0,-24} {1,-30} lines={2,4} nest={3} params={4} cyclo={5}" -f $_.File, $_.Name, $_.Lines, $_.MaxNest, $_.Params, $_.Cyclomatic
}

Write-Host ""
Write-Host "-- violations --" -ForegroundColor Cyan
if ($violations.Count -eq 0) {
    Write-Host "none" -ForegroundColor Green
} else {
    $violations | ForEach-Object { Write-Host $_ -ForegroundColor Yellow }
}

Write-Host ""
Write-Host ("readability: {0} violation(s), {1} function(s), {2} code line(s)" -f $violations.Count, $funcStats.Count, $totalLines)
if ($violations.Count -gt 0) { exit 1 } else { exit 0 }
