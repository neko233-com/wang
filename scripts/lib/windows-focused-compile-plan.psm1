#requires -Version 7.7
Set-StrictMode -Version Latest

# Inert compile manifest only. No launcher, Cargo environment, lease, or Job.
# The caller must separately own and verify Git, toolchain and process custody.
Import-Module (Join-Path $PSScriptRoot 'windows-job-evidence.psm1') -ErrorAction Stop

$strictUtf8 = [Text.UTF8Encoding]::new($false, $true)
$catalog = [ordered]@{
    wang_core = @('wang-core', 'lib', 'crates/wang-core/src/lib.rs')
    d07_client_archive = @('wang-embed', 'test', 'crates/wang-embed/tests/d07_client_archive.rs')
    wang_aot = @('wang-aot', 'lib', 'crates/wang-aot/src/lib.rs')
}

function Need([bool]$Ok, [string]$Why) { if (!$Ok) { throw $Why } }

function ExactFields($Row, [string[]]$Keys, [string]$Context) {
    Need ($Row -is [Collections.IDictionary] -and $Row.PSBase.Count -eq $Keys.Count) "Unexpected $Context fields"
    foreach ($key in $Keys) {
        Need (@($Row.PSBase.Keys) -ccontains $key) "Missing exact $Context field: $key"
    }
}

function NoDuplicateFields([Text.Json.JsonElement]$Node) {
    if ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Object) {
        $keys = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        foreach ($p in $Node.EnumerateObject()) {
            Need ($keys.Add($p.Name)) 'Duplicate or case-ambiguous JSON key'
            NoDuplicateFields $p.Value
        }
    } elseif ($Node.ValueKind -eq [Text.Json.JsonValueKind]::Array) {
        foreach ($v in $Node.EnumerateArray()) { NoDuplicateFields $v }
    }
}

function IsOid($Value) {
    $Value -is [string] -and $Value -cmatch '\A[a-f0-9]{40}\z' -and $Value -cne ('0' * 40)
}

function IsSha($Value) { $Value -is [string] -and $Value -cmatch '\A[A-F0-9]{64}\z' }

function CheckRelativeSource($Path) {
    Need ($Path -is [string] -and $Path.Length -le 220 -and
        $Path -cmatch '\A[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*\z') 'Unsafe relative source path'
    foreach ($part in $Path.Split('/')) {
        Need ($part.Length -le 96 -and !$part.EndsWith('.') -and
            $part -notmatch '\A(?:con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|\z)' -and
            $part -ine '.git') 'Unsafe Windows source path component'
    }
}

function ReadPlanBytes([byte[]]$Bytes, [string]$PlanSha256) {
    Need ((IsSha $PlanSha256) -and $Bytes.Length -ge 1 -and $Bytes.Length -le 262144) 'Invalid expected manifest digest or size'
    $actual = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes))
    Need ($actual -ceq $PlanSha256) 'Manifest bytes do not match approved SHA-256'
    $text = $strictUtf8.GetString($Bytes)
    $options = [Text.Json.JsonDocumentOptions]::new()
    $options.MaxDepth = 12
    $document = [Text.Json.JsonDocument]::Parse($text, $options)
    try { NoDuplicateFields $document.RootElement } finally { $document.Dispose() }
    return ,(ConvertFrom-Json -InputObject $text -AsHashtable -Depth 12 -DateKind String)
}

function ResolveRole($Name, $Row, $Pinned) {
    Need (@($catalog.Keys) -ccontains $Name) "Unknown compile target role: $Name"
    ExactFields $Row @('selectors','direct_dependencies') 'role'
    $meta = $catalog[$Name]
    Need ($Row.selectors -is [array] -and $Row.selectors.Count -in (1..24)) 'Invalid selector roster length'
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($selector in $Row.selectors) {
        Need ($selector -is [string] -and $selector.Length -le 360 -and
            $selector -cmatch '\A[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*\z' -and
            $seen.Add($selector)) 'Invalid or duplicate exact test selector'
    }
    $deps = $Row.direct_dependencies
    Need ($deps -is [array] -and $deps.Count -in (1..64) -and $deps[0] -ceq $meta[2]) 'Wrong role entrypoint dependency'
    $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($edge in $deps) {
        CheckRelativeSource $edge
        Need ($seen.Add($edge) -and $Pinned.ContainsKey($edge) -and $null -ne $Pinned[$edge].sha256) 'Duplicate, absent, or unpinned role dependency'
    }
    [pscustomobject]@{
        Name=$Name; Package=$meta[0]; Kind=$meta[1]; EntryPoint=$meta[2]
        ManifestPath='crates/'+$meta[0]+'/Cargo.toml'
        Selectors=[string[]]$Row.selectors; DirectDependencies=[string[]]$deps
    }
}

function ConvertTo-WangFocusedCompilePlan {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][AllowEmptyCollection()][byte[]]$Bytes,
        [Parameter(Mandatory)][string]$PlanSha256
    )
    $p = ReadPlanBytes $Bytes $PlanSha256
    ExactFields $p @('schema','source','tree','parent','baseline','baseline_tree','worktree','profile','changed','inputs','roles') 'compile plan'
    Need ($p.schema -is [string] -and $p.schema -ceq 'wang-windows-focused-compile/1') 'Unknown compile plan schema'
    foreach ($key in 'source','tree','parent','baseline','baseline_tree') {
        Need (IsOid $p[$key]) "Invalid exact Git OID: $key"
    }
    Need ($p.source -cne $p.parent -and $p.source -cne $p.baseline -and
        $p.worktree -is [string] -and $p.worktree -cmatch '\Afos-[a-z0-9][a-z0-9-]{0,67}[a-z0-9]\z') 'Invalid isolated candidate identity'
    Need ($p.profile -is [string] -and $p.profile -cin @('ordinary','publisher-archives')) 'Unknown compile feature profile'
    Need ($p.changed -is [Collections.IDictionary] -and $p.changed.PSBase.Count -in (1..128) -and
        $p.inputs -is [Collections.IDictionary] -and $p.inputs.PSBase.Count -le 128 -and
        $p.roles -is [Collections.IDictionary] -and $p.roles.PSBase.Count -in (1..$catalog.Count)) 'Invalid scope or role count'
    $pathNames = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $pins = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::Ordinal)
    foreach ($entry in @(@{Table=$p.changed; Changed=$true}, @{Table=$p.inputs; Changed=$false})) {
        foreach ($path in $entry.Table.PSBase.Keys) {
            CheckRelativeSource $path
            Need ($pathNames.Add($path)) 'Source pin overlaps an existing Windows path'
            $row = $entry.Table[$path]
            $fields = if ($entry.Changed) { @('status','blob','sha256') } else { @('blob','sha256') }
            ExactFields $row $fields 'source pin'
            $status = if ($entry.Changed) { $row.status } else { $null }
            Need (!$entry.Changed -or ($status -is [string] -and $status -cin @('A','M','D'))) 'Unsupported changed source status'
            if ($status -ceq 'D') {
                Need ($null -eq $row.blob -and $null -eq $row.sha256) 'Deleted path must not grant a physical file input'
            } else {
                Need ((IsOid $row.blob) -and (IsSha $row.sha256)) 'Invalid source blob or physical digest'
            }
            $pins.Add($path,[pscustomobject]@{status=$status; blob=$row.blob; sha256=$row.sha256})
        }
    }

    # Catalog order, not untrusted object order, determines the complete argv.
    foreach ($name in $p.roles.PSBase.Keys) {
        Need (@($catalog.Keys) -ccontains $name) "Unknown compile target role: $name"
    }
    $roles = @(foreach ($name in $catalog.Keys) {
        if (@($p.roles.PSBase.Keys) -ccontains $name) { ResolveRole $name $p.roles[$name] $pins }
    })
    $count = 0
    foreach ($role in $roles) { $count += $role.Selectors.Count }
    Need ($count -le 24) 'Too many selected compile test names'
    Need ($p.profile -cne 'publisher-archives' -or @($roles.Name) -ccontains 'wang_core') 'Publisher profile requires the Core role'

    $argv = @('test','--no-run','--locked','--offline','-j2')
    $packages = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($role in $roles) {
        if ($packages.Add($role.Package)) { $argv += @('-p',$role.Package) }
    }
    if ($roles.Kind -ccontains 'lib') { $argv += '--lib' }
    foreach ($role in $roles) {
        if ($role.Kind -ceq 'test') { $argv += @('--test',$role.Name) }
    }
    if ($p.profile -ceq 'publisher-archives') { $argv += @('--features','wang-core/publisher-archives') }
    $argv += '--message-format=json-render-diagnostics'
    [pscustomobject]@{
        Schema=$p.schema; PlanSha256=$PlanSha256; Source=$p.source; Tree=$p.tree
        Parent=$p.parent; Baseline=$p.baseline; BaselineTree=$p.baseline_tree
        Worktree=$p.worktree; Profile=$p.profile; Pins=$pins; Roles=$roles; Argv=[string[]]$argv
    }
}

function Read-WangFocusedCompilePlan {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string]$Path,
        [Parameter(Mandatory)][string]$PlanSha256
    )
    $file = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
    Need ($file -is [IO.FileInfo] -and $file.Length -ge 1 -and $file.Length -le 262144) 'Manifest byte view exceeds its envelope'
    $held = Open-WangHeldFile -Path $Path -Sha256 $PlanSha256 -ReadBytes
    try { ConvertTo-WangFocusedCompilePlan -Bytes $held.Bytes -PlanSha256 $PlanSha256 }
    finally { $held.Stream.Dispose() }
}

function Assert-WangFocusedCompileGit {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Plan,
        [Parameter(Mandatory)][Collections.IDictionary]$Observed
    )
    # The caller observes these using its pinned local Git (all commands rc0).
    # A manifest is never a source of observation or clean-Git authority.
    ExactFields $Observed @('source','tree','parent','baseline_tree','branch','porcelain','changed_rows','tree_rows') 'Git observation'
    Need ($Observed.source -ceq $Plan.Source -and $Observed.tree -ceq $Plan.Tree -and
        $Observed.parent -ceq $Plan.Parent -and $Observed.baseline_tree -ceq $Plan.BaselineTree -and
        $Observed.branch -ceq $Plan.Worktree -and $Observed.porcelain -is [array] -and
        $Observed.porcelain.Count -eq 0) 'Git candidate identity or clean state changed'
    $change = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    $entries = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)
    foreach ($path in $Plan.Pins.PSBase.Keys) {
        $row = $Plan.Pins[$path]
        if ($null -ne $row.status) { [void]$change.Add($row.status+[char]9+$path) }
        if ($row.status -cne 'D') { [void]$entries.Add('100644 blob '+$row.blob+[char]9+$path) }
    }
    Need ($Observed.changed_rows -is [array] -and $Observed.changed_rows.Count -eq $change.Count -and
        $change.SetEquals([string[]]$Observed.changed_rows)) 'Git changed paths differ from the approved delta'
    Need ($Observed.tree_rows -is [array] -and $Observed.tree_rows.Count -eq $entries.Count -and
        $entries.SetEquals([string[]]$Observed.tree_rows)) 'Git blobs, modes, or path spellings differ'
}

function Assert-WangFocusedCompileFiles {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)]$Plan,
        [Parameter(Mandatory)][string]$WorktreesRoot
    )
    # Read-only preflight, not a guarantee that later Git or Cargo stayed clean.
    # A producer has to call this before and after compilation.
    Need ($IsWindows -and $WorktreesRoot -cmatch '\A[A-Za-z]:\\' -and
        $WorktreesRoot -ceq [IO.Path]::GetFullPath($WorktreesRoot) -and
        $WorktreesRoot.IndexOf(':',2) -lt 0 -and
        [IO.DriveInfo]::new([IO.Path]::GetPathRoot($WorktreesRoot)).DriveType -eq [IO.DriveType]::Fixed) 'Expected canonical fixed-volume worktree root'
    Need ($Plan.Worktree -is [string] -and $Plan.Worktree -cmatch '\Afos-[a-z0-9][a-z0-9-]{0,67}[a-z0-9]\z' -and
        $Plan.Pins.PSBase.Count -in (1..256)) 'Invalid isolated worktree or pin state'
    $candidate = Join-Path $WorktreesRoot $Plan.Worktree
    $dir = Get-Item -LiteralPath $candidate -Force
    Need ($dir -is [IO.DirectoryInfo] -and $dir.Name -ceq $Plan.Worktree) 'Physical worktree leaf is not exact'
    for ($item = $dir; $null -ne $item; $item = $item.Parent) {
        Need ($item -is [IO.DirectoryInfo] -and !$item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint)) 'Worktree or ancestor is not a plain directory'
    }

    [long]$remaining = 64MB
    foreach ($rel in $Plan.Pins.PSBase.Keys) {
        CheckRelativeSource $rel
        $row = $Plan.Pins[$rel]
        $segments = $rel.Split('/')
        $path = $candidate
        for ($index=0; $index -lt $segments.Count; $index++) {
            $path = Join-Path $path $segments[$index]
            try { $item = Get-Item -LiteralPath $path -Force -ErrorAction Stop }
            catch [Management.Automation.ItemNotFoundException] {
                Need ($row.status -ceq 'D') "Required physical source is absent: $rel"
                break
            }
            Need (!$item.Attributes.HasFlag([IO.FileAttributes]::ReparsePoint) -and
                $item.Name -ceq $segments[$index]) "Reparse or non-exact physical source spelling: $rel"
            if ($index -lt $segments.Count-1) {
                Need ($item -is [IO.DirectoryInfo]) "Source parent is not a directory: $rel"
                continue
            }
            Need ($row.status -cne 'D' -and (IsSha $row.sha256) -and $item -is [IO.FileInfo]) "Invalid live physical source pin: $rel"
            $stream = [IO.File]::Open($path, 'Open', 'Read', 'Read')
            try {
                $length = $stream.Length
                Need ($length -le 12MB -and $length -le $remaining) "Physical manifest source byte budget exceeded: $rel"
                $sha = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($stream))
                Need ($sha -ceq $row.sha256 -and $stream.Position -eq $length -and $stream.Length -eq $length) "Physical source digest differs: $rel"
                $remaining -= $length
            } finally { $stream.Dispose() }
        }
    }
}

Export-ModuleMember -Function ConvertTo-WangFocusedCompilePlan, Read-WangFocusedCompilePlan, Assert-WangFocusedCompileGit, Assert-WangFocusedCompileFiles
