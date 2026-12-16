# Windows local small-package input fixtures. Importing this module has no side effects.
function Invoke-WangSmallPackageFixture {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][System.Collections.IDictionary]$Files,
        [Parameter(Mandatory)][scriptblock]$Body,
        [string]$Root = [IO.Path]::GetTempPath()
    )

    if (!$IsWindows) { throw 'Small-package fixture custody requires Windows.' }

    # Validate the whole plan before opening any disk writer or calling Body.
    $maximum = 8MB
    $reserve = 16MB
    if ($Files.Count -lt 1 -or $Files.Count -gt 16) {
        throw 'Small-package fixture requires 1 to 16 files.'
    }

    $sum = 0L
    $inputs = [ordered]@{}
    foreach ($name in $Files.Keys) {
        if ($name -isnot [string] -or $name -cnotmatch '\A[a-z0-9][a-z0-9_.-]{0,63}\z' -or
            $name.EndsWith('.') -or $inputs.Contains($name)) {
            throw 'Small-package fixture name is not one unique simple lowercase leaf.'
        }
        $bytes = $Files[$name]
        if ($bytes -isnot [byte[]]) { throw 'Small-package fixture input must be a byte array.' }
        if ($bytes.LongLength -gt $maximum - $sum) {
            throw 'Small-package fixture payload exceeds 8 MiB.'
        }
        $sum += $bytes.LongLength
        $inputs[$name] = $bytes
    }

    if (![IO.Path]::IsPathFullyQualified($Root)) { throw 'Fixture root must be absolute.' }
    $path = [IO.Path]::GetFullPath($Root)
    if ($path -cnotmatch '^[A-Za-z]:\\') { throw 'Fixture root must be on a local drive.' }
    $dir = [IO.DirectoryInfo]::new($path)
    for ($parent = $dir; $null -ne $parent; $parent = $parent.Parent) {
        if (!$parent.Exists -or ($parent.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Fixture root must already exist, with no reparse-point ancestors.'
        }
    }
    $drive = [IO.DriveInfo]::new($dir.Root.FullName)
    if (!$drive.IsReady -or $drive.DriveType -ne [IO.DriveType]::Fixed -or
        $drive.AvailableFreeSpace -lt ($sum + $reserve)) {
        throw 'Insufficient local fixture volume space for payload and safety reserve.'
    }

    $token = [guid]::NewGuid().ToString('N')
    $paths = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
    $owned = [Collections.Generic.List[IO.FileStream]]::new()
    $cleanup = [Collections.Generic.List[string]]::new()
    $primary = $null
    $answer = $null
    try {
        foreach ($name in $inputs.Keys) {
            $leaf = [IO.Path]::Combine($dir.FullName, "wang-small-$token-$name")
            $stream = [IO.FileStream]::new(
                $leaf, [IO.FileMode]::CreateNew, [IO.FileAccess]::ReadWrite,
                [IO.FileShare]::Read, 8192, [IO.FileOptions]::DeleteOnClose
            )
            $owned.Add($stream)
            $paths[$name] = $leaf
            $bytes = $inputs[$name]
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush()
        }

        # The caller may read these original files using a handle that shares
        # READ, WRITE and DELETE, and must retire all consumer readers first.
        # Only the files allocated here are covered; no tree, caller outputs,
        # cluster metadata, Cargo cache, or arbitrary child writes are owned.
        $answer = & $Body ([Collections.ObjectModel.ReadOnlyDictionary[string,string]]::new($paths))
    } catch {
        $primary = $_
    } finally {
        for ($i = $owned.Count - 1; $i -ge 0; $i--) {
            try { $owned[$i].Dispose() }
            catch { $cleanup.Add($_.Exception.Message) }
        }
        foreach ($leaf in $paths.Values) {
            if ([IO.File]::Exists($leaf)) { $cleanup.Add("Owned fixture remains: $leaf") }
        }
    }

    if ($null -ne $primary) {
        if ($cleanup.Count) { $primary.Exception.Data['WangFixtureCleanup'] = $cleanup.ToArray() }
        $PSCmdlet.ThrowTerminatingError($primary)
    }
    if ($cleanup.Count) { throw ($cleanup -join '; ') }
    return $answer
}

Export-ModuleMember -Function Invoke-WangSmallPackageFixture
