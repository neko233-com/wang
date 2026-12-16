#requires -Version 7.7
# Pure parser and comparison cases: no worktree, Cargo, Job or runtime.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot '../lib/windows-focused-compile-plan.psm1') -ErrorAction Stop

function Pin([string]$Blob) { [ordered]@{blob=($Blob*40);sha256=('A'*64)} }
function Sample {
    [ordered]@{
        schema='wang-windows-focused-compile/1'
        source=('b'*40);tree=('c'*40);parent=('d'*40)
        baseline=('e'*40);baseline_tree=('f'*40)
        worktree='fos-current-focused-plan'; profile='publisher-archives'
        changed=[ordered]@{
            'crates/wang-core/src/lib.rs'=[ordered]@{status='M';blob=('1'*40);sha256=('A'*64)}
            'crates/wang-core/src/deleted.rs'=[ordered]@{status='D';blob=$null;sha256=$null}
        }
        inputs=[ordered]@{
            'crates/wang-embed/tests/d07_client_archive.rs'=(Pin '2')
            'crates/wang-aot/src/lib.rs'=(Pin '3')
            'tests/fixtures/d07-client/main.wang'=(Pin '4')
        }
        roles=[ordered]@{
            wang_aot=[ordered]@{selectors=@('tests::one');direct_dependencies=@('crates/wang-aot/src/lib.rs')}
            d07_client_archive=[ordered]@{
                selectors=@('authored_app_archive_hot_replaces_one_module_without_losing_client_state')
                direct_dependencies=@('crates/wang-embed/tests/d07_client_archive.rs','tests/fixtures/d07-client/main.wang')
            }
            wang_core=[ordered]@{selectors=@('project_shards::tests::one');direct_dependencies=@('crates/wang-core/src/lib.rs')}
        }
    }
}
function ParseText([string]$Text) {
    $bytes = [Text.Encoding]::UTF8.GetBytes($Text)
    $sha = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes))
    ConvertTo-WangFocusedCompilePlan -Bytes $bytes -PlanSha256 $sha
}
function Parse($Plan) { ParseText ($Plan | ConvertTo-Json -Depth 10 -Compress) }
function Reject([scriptblock]$Action, [string]$Prefix) {
    try { [void](& $Action) } catch {
        if (!$_.Exception.Message.StartsWith($Prefix,[StringComparison]::Ordinal)) { throw }
        return
    }
    throw "Missing expected refusal: $Prefix"
}

$p = Sample
$resolved = Parse $p
$argv = 'test|--no-run|--locked|--offline|-j2|-p|wang-core|-p|wang-embed|-p|wang-aot|--lib|--test|d07_client_archive|--features|wang-core/publisher-archives|--message-format=json-render-diagnostics'
if (($resolved.Argv -join '|') -cne $argv -or ($resolved.Roles.Name -join '|') -cne 'wang_core|d07_client_archive|wang_aot') {
    throw 'Roles did not construct the fixed grouped compile'
}
function Observed($Plan) {
    [ordered]@{
        source=$Plan.source;tree=$Plan.tree;parent=$Plan.parent;baseline_tree=$Plan.baseline_tree
        branch=$Plan.worktree;porcelain=@();changed_rows=@(
            "M$([char]9)crates/wang-core/src/lib.rs", "D$([char]9)crates/wang-core/src/deleted.rs"
        )
        tree_rows=@(
            "100644 blob $('1'*40)$([char]9)crates/wang-core/src/lib.rs",
            "100644 blob $('2'*40)$([char]9)crates/wang-embed/tests/d07_client_archive.rs",
            "100644 blob $('3'*40)$([char]9)crates/wang-aot/src/lib.rs",
            "100644 blob $('4'*40)$([char]9)tests/fixtures/d07-client/main.wang"
        )
    }
}
Assert-WangFocusedCompileGit -Plan $resolved -Observed (Observed $p)
$q = Sample; $q.source='2'*40; $q.tree='3'*40; $q.worktree='fos-next-focused-plan'
$next = Parse $q
Assert-WangFocusedCompileGit -Plan $next -Observed (Observed $q)
Reject { Assert-WangFocusedCompileGit -Plan $next -Observed (Observed $p) } 'Git candidate identity'
$bad = Observed $q; $bad.porcelain=@('?? rogue')
Reject { Assert-WangFocusedCompileGit -Plan $next -Observed $bad } 'Git candidate identity'
$bad = Observed $q; $bad.tree_rows[0]=$bad.tree_rows[0].Replace('100644','120000')
Reject { Assert-WangFocusedCompileGit -Plan $next -Observed $bad } 'Git blobs, modes, or path spellings differ'

$q = Sample; $q['argv']=@('run','--')
Reject { Parse $q } 'Unexpected compile plan fields'
$q = Sample; $q['env']=@{PATH='injected'}
Reject { Parse $q } 'Unexpected compile plan fields'
$q = Sample; $q.profile='all-features'
Reject { Parse $q } 'Unknown compile feature profile'
$q = Sample; $q.roles['unchecked_runner']=$q.roles.wang_core
$q.roles.Remove('wang_aot')
Reject { Parse $q } 'Unknown compile target role'
$q = Sample; $q.worktree='../wrong'
Reject { Parse $q } 'Invalid isolated candidate identity'
$q = Sample; $q.inputs['tests/../escape']=(Pin 'a')
Reject { Parse $q } 'Unsafe Windows source path component'
$q = Sample; $q.inputs['tests/COn.txt']=(Pin 'a')
Reject { Parse $q } 'Unsafe Windows source path component'
$q = Sample; $q.inputs['crates/wang-core/SRC/lib.rs']=(Pin 'a')
Reject { Parse $q } 'Source pin overlaps'
$q = Sample; $q.roles.wang_core.selectors=@('--ignored')
Reject { Parse $q } 'Invalid or duplicate exact test selector'
$q = Sample; $q.roles.wang_core.selectors=@('tests::same','tests::same')
Reject { Parse $q } 'Invalid or duplicate exact test selector'
$q = Sample; $q.roles.wang_core.direct_dependencies+= 'crates/wang-core/src/deleted.rs'
Reject { Parse $q } 'Duplicate, absent, or unpinned role dependency'
$raw = (Sample) | ConvertTo-Json -Depth 10 -Compress
Reject { ParseText ('{"Source":"'+('b'*40)+'",'+$raw.Substring(1)) } 'Duplicate or case-ambiguous JSON key'
Reject { ConvertTo-WangFocusedCompilePlan -Bytes ([Text.Encoding]::UTF8.GetBytes($raw)) -PlanSha256 ('B'*64) } 'Manifest bytes do not match approved SHA-256'
'Focused Windows compile manifest: pure schema/argv/Git comparison checks passed'
