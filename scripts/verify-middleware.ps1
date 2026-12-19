#requires -Version 7.5
[CmdletBinding()]
param(
    [string]$Wang = $(if ($IsWindows) { './target/debug/wang.exe' } else { './target/debug/wang' }),
    [ValidateSet('vm','native','both')][string]$Mode = 'both',
    [string]$Only,
    [int]$RedisPort = 16379,
    [int]$PgPort = 15432,
    [int]$MySqlPort = 13306,
    [int]$KafkaPort = 19092,
    [int]$MongoPort = 17017
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
$cli = (Resolve-Path -LiteralPath (Join-Path $root $Wang)).Path
$docker = 'docker'
$context = 'kiri'
function Kiri([string[]]$Argv) { & $docker --context $context @Argv }
function Wait-Port([int]$Port) {
    for ($i = 0; $i -lt 60; $i++) {
        $client = [Net.Sockets.TcpClient]::new()
        try {
            $client.Connect('127.0.0.1', $Port)
            return
        } catch {
        } finally {
            $client.Dispose()
        }
        Start-Sleep -Milliseconds 250
    }
    throw "forwarded port $Port did not become ready"
}
function Wait-Exec([string]$Name, [string[]]$Check, [int]$Port) {
    $PSNativeCommandUseErrorActionPreference = $false
    for ($i = 0; $i -lt 60; $i++) {
        & $docker --context $context exec $Name @Check *> $null
        if ($LASTEXITCODE -eq 0) { break }
        Start-Sleep -Milliseconds 500
    }
    if ($LASTEXITCODE -ne 0) { throw "service $Name did not become ready" }
    Wait-Port $Port
}
$redisPort = $RedisPort
$pgPort = $PgPort
$mysqlPort = $MySqlPort
$kafkaPort = $KafkaPort
$mongoPort = $MongoPort
$started = @()
try {
    $names = if ($Only) { $Only.Split(',').Trim() } else { @('wang-redis','wang-pg','wang-mysql','wang-kafka','wang-mongo') }
    if ($names -contains 'wang-redis') {
        Kiri @('run','-d','--rm','--name','wang-it-redis','--memory','64m','--cpus','0.25','--pids-limit','64',
            '-p',"127.0.0.1:${redisPort}:6379",'redis:7-alpine','redis-server','--save','','--appendonly','no') | Out-Null
        $started += 'wang-it-redis'
        Wait-Exec 'wang-it-redis' @('redis-cli','-p','6379','ping') $redisPort
        $env:WANG_REDIS_PORT = [string]$redisPort
        $env:WANG_IT_KEY = 'wang:it:key'
    }
    if ($names -contains 'wang-pg') {
        Kiri @('run','-d','--rm','--name','wang-it-pg','--memory','128m','--cpus','0.5','--pids-limit','128',
            '-e','POSTGRES_HOST_AUTH_METHOD=trust','-e','POSTGRES_PASSWORD=wang','-e','POSTGRES_DB=wang',
            '-p',"127.0.0.1:${pgPort}:5432",'postgres:16-alpine','postgres','-c','shared_buffers=16MB','-c','fsync=off') | Out-Null
        $started += 'wang-it-pg'
        Wait-Exec 'wang-it-pg' @('pg_isready','-U','postgres','-d','wang') $pgPort
        $env:WANG_PG_PORT = [string]$pgPort
    }
    if ($names -contains 'wang-mysql') {
        Kiri @('run','-d','--rm','--name','wang-it-mysql','--memory','256m','--cpus','0.5','--pids-limit','128',
            '-e','MARIADB_ROOT_PASSWORD=wangpass','-e','MYSQL_DATABASE=wang',
            '-p',"127.0.0.1:${mysqlPort}:3306",'mariadb:11','--skip-name-resolve') | Out-Null
        $started += 'wang-it-mysql'
        Wait-Exec 'wang-it-mysql' @('mariadb','-h','127.0.0.1','-u','root','-pwangpass','-e','SELECT 1') $mysqlPort
        $env:WANG_MYSQL_PORT = [string]$mysqlPort
        $env:WANG_MYSQL_PASSWORD = 'wangpass'
    }
    if ($names -contains 'wang-mongo') {
        $mongoName = "wang-it-mongo-$PID"
        Kiri @('run','-d','--rm','--name',$mongoName,'--memory','768m','--cpus','0.5','--pids-limit','512',
            '-p',"127.0.0.1:${mongoPort}:27017",'mongo:7','--bind_ip_all') | Out-Null
        $started += $mongoName
        Wait-Port $mongoPort
        $env:WANG_MONGO_PORT = [string]$mongoPort
    }
    if ($names -contains 'wang-kafka') {
        Kiri @('run','-d','--rm','--name','wang-it-kafka','--memory','512m','--cpus','0.5','--pids-limit','256',
            '-p',"127.0.0.1:${kafkaPort}:9092",'apache/kafka:3.9.0') | Out-Null
        $started += 'wang-it-kafka'
        $ready = $false
        for ($i = 0; $i -lt 90; $i++) {
            $logs = (& $docker --context $context logs wang-it-kafka 2>&1 | Out-String)
            if ($logs -match 'Kafka Server started') { $ready = $true; break }
            Start-Sleep -Milliseconds 500
        }
        if (-not $ready) { throw 'service wang-it-kafka did not become ready' }
        Wait-Port $kafkaPort
        $env:WANG_KAFKA_PORT = [string]$kafkaPort
    }
    $PSNativeCommandUseErrorActionPreference = $false
    $passed = 0
    $failed = 0
    foreach ($name in $names) {
        $test = if ($name -eq 'wang-redis') { "$root/libraries/wang-redis/integration/RedisIntegration.test.wang" }
                elseif ($name -eq 'wang-pg') { "$root/libraries/wang-pg/integration/PgIntegration.test.wang" }
                elseif ($name -eq 'wang-mysql') { "$root/libraries/wang-mysql/integration/MysqlIntegration.test.wang" }
                elseif ($name -eq 'wang-kafka') { "$root/libraries/wang-kafka/integration/KafkaIntegration.test.wang" }
                elseif ($name -eq 'wang-mongo') { "$root/libraries/wang-mongo/integration/MongoIntegration.test.wang" }
                else { throw "No integration suite for $name" }
        $modes = if ($Mode -eq 'both') { @('vm','native') } else { @($Mode) }
        foreach ($m in $modes) {
            $argv = @('test',$test,'--strict','-q')
            if ($m -eq 'native') { $argv += '--native' }
            $output = & $cli @argv 2>&1
            $ok = ($LASTEXITCODE -eq 0) -and ($output -match '(result: [1-9]\d* passed|native: [1-9]\d* passed)')
            if ($ok) { $passed++; Write-Output "PASS $name ($m)" } else { $failed++; Write-Output ("FAIL $name ($m)`n" + ($output -join "`n")) }
        }
    }
    Write-Output "middleware : $passed passed, $failed failed"
    if ($failed) { exit 1 }
} finally {
    $PSNativeCommandUseErrorActionPreference = $false
    foreach ($name in $started) { & $docker --context $context rm -f $name *> $null }
}