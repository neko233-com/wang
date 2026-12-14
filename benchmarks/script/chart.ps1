#requires -Version 7.4
param([Parameter(Mandatory)][string]$Samples)
$ErrorActionPreference='Stop'
[Threading.Thread]::CurrentThread.CurrentCulture=[Globalization.CultureInfo]::InvariantCulture
$src=Get-Content -Raw -LiteralPath $Samples | ConvertFrom-Json
$folder=Split-Path (Resolve-Path -LiteralPath $Samples).Path
function Median($series) {
    $arr=@($series | Sort-Object)
    $mid=$arr.Count -shr 1
    if ($arr.Count%2) { return $arr[$mid] }
    return ($arr[$mid-1]+$arr[$mid])/2
}
$engines='Wang Script','Rust','Go','TypeScript','pwsh'
$colors='#03685e','#bb511f','#1172a7','#5746b3','#64748b'
$titles=[ordered]@{start='启动 · 输出 42'; compute='整数计算 · 20 万轮'; filter='管道 · 筛选 2 万行'}
$rows=foreach ($task in $titles.Keys) {
    foreach ($engine in $engines) {
        $s=@($src.samples | Where-Object { $_.task -ceq $task -and $_.engine -ceq $engine })
        if ($s.Count -ne $src.runs -or @($s.run|Sort-Object -Unique).Count -ne $src.runs) { throw 'Incomplete samples' }
        $mem=@($s.peakBytes|Where-Object {$_ -gt 0})
        [pscustomobject]@{task=$task; engine=$engine; ms=Median $s.ms
            minMs=($s.ms|Measure-Object -Minimum).Minimum; maxMs=($s.ms|Measure-Object -Maximum).Maximum
            MiB=if ($mem.Count -eq $s.Count) { (Median $mem)/1MB } else { $null }}
    }
}
$rows | Export-Csv -LiteralPath "$folder/summary.csv"
$label=[Security.SecurityElement]::Escape("$($src.environment.os) · $($src.environment.arch) · $($src.environment.cpu.Trim())")
$svg=@(
    '<svg xmlns="http://www.w3.org/2000/svg" width="1160" height="880" viewBox="0 0 1160 880" role="img" aria-labelledby="title">'
    '<title id="title">Wang Script、Rust、Go、TypeScript 与 pwsh 进程耗时及峰值内存中位数</title>'
    '<rect width="1160" height="880" fill="#f1f5f9"/>'
    '<g font-family="Segoe UI, Microsoft YaHei, PingFang SC, sans-serif" fill="#132f44">'
    '<text x="36" y="50" font-size="30" font-weight="700">Wang Script  /  短任务实测</text>'
    "<text x='36' y='82' font-size='16' fill='#425568'>$label</text>"
    "<text x='1120' y='48' text-anchor='end' font-size='17'>每项 $($src.runs) 次 · 中位数 · 越小越好</text>"
    '<text x="212" y="126" font-size="17" font-weight="600">端到端耗时（ms）</text>'
    '<text x="702" y="126" font-size="17" font-weight="600">峰值驻留内存（MiB）</text>'
    $y=142
    foreach ($task in $titles.Keys) {
        $set=@($rows | Where-Object task -eq $task)
        "<rect x='24' y='$y' width='1112' height='211' rx='12' fill='white'/>"
        "<text x='44' y='$($y+30)' font-size='17' font-weight='700'>$($titles[$task])</text>"
        for ($i=0; $i -lt $engines.Count; $i++) {
            $cy=$y+55+32*$i
            $color=$colors[$i]
            "<text x='44' y='$($cy+6)' font-size='16' font-weight='600' fill='$color'>$($engines[$i])</text>"
            foreach ($key in 'ms','MiB') {
                $x=if ($key -eq 'ms'){212}else{702}
                $max=($set.$key|Measure-Object -Maximum).Maximum
                $v=$set[$i].$key
                $text='N/A'
                if ($null -ne $v) {
                    $w=[math]::Round($v*325/$max,2)
                    $text=$v.ToString('F2')
                    "<rect x='$x' y='$($cy-7)' width='325' height='14' rx='3' fill='#edf2f7'/>"
                    "<rect x='$x' y='$($cy-7)' width='$w' height='14' rx='3' fill='$color'/>"
                }
                "<text x='$($x+403)' y='$($cy+6)' text-anchor='end' font-size='16'>$text</text>"
            }
        }
        $y+=224
    }
    '<text x="36" y="834" font-size="15">每组每列独立线性刻度，从零开始。含进程启动和标准流；不含预编译。每轮按相同预期校验完整输出。</text>'
    '<text x="36" y="859" font-size="15">Wang 使用解释器；Rust 与 Go 预编译；TypeScript 由 Node 直接运行；pwsh 不加载用户配置。</text>'
    '</g></svg>'
)
$svg | Set-Content -LiteralPath "$folder/comparison.svg" -Encoding utf8
