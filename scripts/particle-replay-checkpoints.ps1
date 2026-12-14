# Internal comparator for examples/particle_replay.wang, not a saved replay format.
function Assert-ParticleReplayCheckpoints([string]$Vm, [string]$Native) {
    $vmReader = $null
    $nativeReader = $null
    try {
        $vmReader = [IO.File]::OpenText($Vm)
        $nativeReader = [IO.File]::OpenText($Native)
        $shape = '\A[1-9][0-9]*:-?[0-9]+:-?[0-9]+\z'
        for ($frame = 1; $frame -le 10000; $frame++) {
            $left = $vmReader.ReadLine()
            $right = $nativeReader.ReadLine()
            $prefix = "${frame}:"
            $reason = if ($null -eq $left -or $null -eq $right) { 'missing checkpoint' }
                elseif ($left -cnotmatch $shape -or $right -cnotmatch $shape -or
                    !$left.StartsWith($prefix, [StringComparison]::Ordinal) -or
                    !$right.StartsWith($prefix, [StringComparison]::Ordinal)) { 'malformed checkpoint' }
                elseif ($left -cne $right) { 'different checkpoints' }
            if ($reason) {
                throw "Particle replay frame ${frame}: $reason; VM=$($left ?? '<missing>'); native=$($right ?? '<missing>')"
            }
        }
        $left = $vmReader.ReadLine()
        $right = $nativeReader.ReadLine()
        if ($null -ne $left -or $null -ne $right) {
            throw "Particle replay frame 10001: extra checkpoint; VM=$($left ?? '<missing>'); native=$($right ?? '<missing>')"
        }
    } finally {
        if ($null -ne $vmReader) { $vmReader.Dispose() }
        if ($null -ne $nativeReader) { $nativeReader.Dispose() }
    }

    if (![System.Linq.Enumerable]::SequenceEqual[byte](
        [IO.File]::ReadAllBytes($Vm), [IO.File]::ReadAllBytes($Native)
    )) {
        throw 'Particle replay bytes differ after 10000 identical checkpoints'
    }
}
