$ErrorActionPreference = 'Stop'
$testEnvironmentBefore = @{}
foreach ($entry in [Environment]::GetEnvironmentVariables('Process').GetEnumerator()) {
    $testEnvironmentBefore[$entry.Key] = [string]$entry.Value
}
$script = Join-Path $PSScriptRoot 'build-windows.ps1'
$tokens = $null
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($script, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw 'Build helper has a PowerShell syntax error.' }
$definition = $ast.Find({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -eq 'Set-PreferredSearchPath'
}, $true)
if (-not $definition) { throw 'Build helper path function is missing.' }
. ([scriptblock]::Create($definition.Extent.Text))
$staticDefinition = $ast.Find({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and
        $node.Name -eq 'Get-StaticCrtFlags'
}, $true)
if (-not $staticDefinition) { throw 'Static CRT flag helper is missing.' }
. ([scriptblock]::Create($staticDefinition.Extent.Text))
$emptyFlags = Get-StaticCrtFlags '' ''
if ($emptyFlags.Plain -cne '-C target-feature=+crt-static' -or $emptyFlags.Encoded) { throw 'Empty static CRT flag setup failed.' }
$plainFlags = Get-StaticCrtFlags '' '-C debuginfo=1'
if ($plainFlags.Plain -cne '-C debuginfo=1 -C target-feature=+crt-static') { throw 'Existing Rust flags were not preserved.' }
$encodedFlags = Get-StaticCrtFlags '-Copt-level=1' '-C debuginfo=1'
if ($encodedFlags.Encoded -cne ('-Copt-level=1' + ([char]0x1f).ToString() + '-Ctarget-feature=+crt-static') -or $encodedFlags.Plain -cne '-C debuginfo=1') { throw 'Encoded Rust flags were not preserved.' }
$preferred = 'C:\SSL\bin'
$first = Set-PreferredSearchPath 'C:\Other;C:\SSL\bin\;C:\More;c:\ssl\BIN' $preferred
if ($first -cne 'C:\SSL\bin;C:\Other;C:\More') { throw 'Path precedence or deduplication failed.' }
$second = Set-PreferredSearchPath $first $preferred
if ($second -cne $first) { throw 'Repeated path setup changed the result.' }
if ((Set-PreferredSearchPath '' $preferred) -cne $preferred) { throw 'Empty path setup failed.' }
$rejected = 0
try { & $script -Test -Clippy } catch {
    if ($_.Exception.Message -notmatch 'cannot be used together') { throw }
    $rejected++
}
try { & $script -TestFilter 'fictional-test' } catch {
    if ($_.Exception.Message -notmatch 'requires -Test') { throw }
    $rejected++
}
try { & $script -Test -Ignored } catch {
    if ($_.Exception.Message -notmatch 'requires -Test and a specific -TestFilter') { throw }
    $rejected++
}
try { & $script -Workspace } catch {
    if ($_.Exception.Message -notmatch 'requires -Test or -Clippy') { throw }
    $rejected++
}
try { & $script -CargoArguments 'test -p fictional-package' } catch {
    if ($_.Exception.Message -notmatch 'Unexpected build arguments') { throw }
    $rejected++
}
try { & $script -Workspace -Test -TestFiltre 'fictional-test' } catch {
    if ($_.Exception.Message -notmatch 'Unexpected build arguments') { throw }
    $rejected++
}
try { & $script -BrowserLibrary } catch {
    if ($_.Exception.Message -notmatch 'requires -Test without -Workspace') { throw }
    $rejected++
}
try { & $script -Workspace -Test -BrowserLibrary } catch {
    if ($_.Exception.Message -notmatch 'requires -Test without -Workspace') { throw }
    $rejected++
}
if ($rejected -ne 8) { throw 'Invalid or unrecognized options were not rejected.' }
$runtimeDefinition = $ast.Find({
    param($node)
    $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Install-OpenSslRuntime'
}, $true)
if (-not $runtimeDefinition) { throw 'Runtime copy function is missing.' }
. ([scriptblock]::Create($runtimeDefinition.Extent.Text))
$target = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../../target')).Path
$fixture = Join-Path $target ('waypoint-runtime-fixture-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $fixture | Out-Null
try {
    $source = Join-Path $fixture 'new.dll'
    $destination = Join-Path $fixture 'libcrypto-test.dll'
    $receipt = Join-Path $fixture 'waypoint-build.json'
    [IO.File]::WriteAllText($source, 'fictional new runtime')
    [IO.File]::WriteAllText($destination, 'fictional old runtime')
    $oldHash = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    @{ profile='debug'; openssl_dll='libcrypto-test.dll'; openssl_sha256=$oldHash } | ConvertTo-Json | Set-Content -LiteralPath $receipt -Encoding UTF8
    Install-OpenSslRuntime $source $destination $receipt 'debug'
    if ([IO.File]::ReadAllText($destination) -ne 'fictional new runtime') { throw 'The known runtime was not updated.' }
    $backups = @(Get-ChildItem -LiteralPath (Join-Path $fixture 'waypoint-openssl-backups') -Filter "$oldHash-*-libcrypto-test.dll" -File)
    if ($backups.Count -ne 1) { throw 'Expected one saved runtime backup.' }
    $backup = $backups[0].FullName
    if ([IO.File]::ReadAllText($backup) -ne 'fictional old runtime') { throw 'The old runtime backup is missing.' }
    [IO.File]::WriteAllText($destination, 'unrecognized runtime')
    $refused = $false
    try { Install-OpenSslRuntime $source $destination $receipt 'debug' } catch {
        if ($_.Exception.Message -notmatch 'does not identify') { throw }
        $refused = $true
    }
    if (-not $refused -or [IO.File]::ReadAllText($destination) -ne 'unrecognized runtime') { throw 'An unrecognized runtime was replaced.' }

    # Exercise the build helper with a fictional OpenSSL layout and a fake
    # Cargo function, including the empty encoded-variable precedence case.
    $fakeOpenSsl = Join-Path $fixture 'fake-openssl'
    New-Item -ItemType Directory -Path (Join-Path $fakeOpenSsl 'include/openssl'), (Join-Path $fakeOpenSsl 'lib'), (Join-Path $fakeOpenSsl 'bin') -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $fakeOpenSsl 'include/openssl/ssl.h'), 'fixture')
    [IO.File]::WriteAllText((Join-Path $fakeOpenSsl 'lib/libcrypto.lib'), 'fixture')
    [IO.File]::WriteAllText((Join-Path $fakeOpenSsl 'bin/libcrypto-fixture.dll'), 'fixture')
    function cargo {
        $global:WaypointBuildTestCargoArgs = @($args)
        if ($env:TEMP -ne (Join-Path $target 'build-temp') -or $env:TMP -ne $fixture) { throw 'Incorrect default or explicit build scratch.' }
        if ($env:CARGO_INCREMENTAL -ne $expectedIncremental) { throw 'Incorrect incremental build setting.' }
        if ($env:OPENSSL_DIR -ne $fakeOpenSsl) { throw 'Private SDK unavailable during build.' }
        if ($env:LIB -cne (Set-PreferredSearchPath $callerLib (Join-Path $fakeOpenSsl 'lib'))) { throw 'Build SDK library path changed.' }
        if ($args[0] -eq 'test' -and $env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY -cne '1') { throw 'The build helper test lane did not require an isolated browser.' }
        if ($env:WAYPOINT_TEST_FLAG_MODE -eq 'build') {
            if ($env:WAYPOINT_TEST_EXPECT_CRT -eq 'static' -and $env:CARGO_ENCODED_RUSTFLAGS -cne ('-Copt-level=1' + ([char]0x1f).ToString() + '-Ctarget-feature=+crt-static')) { throw 'Default static CRT flag was not passed to Cargo.' }
            if ($env:WAYPOINT_TEST_EXPECT_CRT -eq 'caller' -and $env:CARGO_ENCODED_RUSTFLAGS -cne '-Copt-level=1') { throw 'Opt-out did not preserve the caller CRT flags.' }
            @{ reason='compiler-artifact'; target=@{ name='waypoint_web'; kind=@('bin') }; executable=$env:WAYPOINT_TEST_ARTIFACT } | ConvertTo-Json -Depth 5 -Compress
            $global:LASTEXITCODE = 0
            return
        }
        if ($env:WAYPOINT_TEST_FLAG_MODE -eq 'no-artifact') {
            $global:LASTEXITCODE = 0
            return
        }
        if ($env:WAYPOINT_TEST_FLAG_MODE -eq 'fail') {
            $global:LASTEXITCODE = 9
            return
        } elseif ($env:WAYPOINT_TEST_FLAG_MODE -eq 'plain') {
            if (Test-Path Env:CARGO_ENCODED_RUSTFLAGS) { throw 'Empty encoded flags overrode plain flags.' }
            if ($env:RUSTFLAGS -cne '-C target-feature=+crt-static') { throw 'Static CRT flag missing from plain flags.' }
        } else {
            if ($env:CARGO_ENCODED_RUSTFLAGS -cne ('-Copt-level=1' + ([char]0x1f).ToString() + '-Ctarget-feature=+crt-static')) { throw 'Static CRT flag missing from encoded flags.' }
            if ($env:RUSTFLAGS -cne '-C debuginfo=1') { throw 'Plain flags changed unexpectedly.' }
        }
        $global:LASTEXITCODE = 0
    }
    $env:WAYPOINT_TEST_FLAG_MODE = 'plain'
    $env:RUSTFLAGS = ''
    $env:CARGO_ENCODED_RUSTFLAGS = ''
    $plainWasPresent = Test-Path Env:RUSTFLAGS
    $encodedWasPresent = Test-Path Env:CARGO_ENCODED_RUSTFLAGS
    $env:TEMP = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Temp'
    $env:TMP = $fixture
    $env:OPENSSL_DIR = 'caller-sdk'
    Remove-Item Env:CARGO_INCREMENTAL -ErrorAction SilentlyContinue
    $expectedIncremental = '0'
    $callerSearchPath = $env:Path
    $callerLib = $env:LIB
    $callerTemp = $env:TEMP
    Remove-Item Env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY -ErrorAction SilentlyContinue
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Test -TestFilter fixture
    if (Test-Path Env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY) { throw 'The isolated browser requirement leaked into the caller environment.' }
    if ($env:TEMP -cne $callerTemp -or $env:Path -cne $callerSearchPath -or $env:LIB -cne $callerLib -or
        $env:OPENSSL_DIR -cne 'caller-sdk' -or (Test-Path Env:CARGO_INCREMENTAL)) { throw 'Build environment leaked after success.' }
    $expectedIncremental = $env:CARGO_INCREMENTAL = '1'
    if ($global:WaypointBuildTestCargoArgs -contains '--workspace' -or $global:WaypointBuildTestCargoArgs -notcontains 'waypoint_web') { throw 'Default test package selection changed.' }
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -BrowserLibrary -Test -TestFilter fixture -Ignored
    if (($global:WaypointBuildTestCargoArgs -join ' ') -cne 'test -p waypoint_browser --lib fixture -- --ignored --test-threads=1') { throw 'Browser library test scope changed.' }
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Test -NoRun
    if ($global:WaypointBuildTestCargoArgs -notcontains '--no-run' -or $global:WaypointBuildTestCargoArgs -contains '--ignored') { throw 'Compile-only tests lost their execution boundary.' }
    $compileOnlyRefused = $false
    try { & $script -NoRun -OpenSslRoot $fakeOpenSsl } catch {
        if ($_.Exception.Message -notmatch '-NoRun requires') { throw }
        $compileOnlyRefused = $true
    }
    if (-not $compileOnlyRefused) { throw 'Compile-only mode was accepted without test compilation.' }
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Workspace -Test -TestFilter fixture
    if ($global:WaypointBuildTestCargoArgs -notcontains '--workspace' -or $global:WaypointBuildTestCargoArgs -contains '-p' -or $global:WaypointBuildTestCargoArgs -notcontains 'fixture') { throw 'Workspace tests did not preserve scope/filter.' }
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Workspace -Clippy
    if ($global:WaypointBuildTestCargoArgs -notcontains '--workspace' -or $global:WaypointBuildTestCargoArgs -notcontains '--all-targets' -or $global:WaypointBuildTestCargoArgs -notcontains '-D') { throw 'Workspace lint lost strict checks.' }
    if ((Test-Path Env:RUSTFLAGS) -ne $plainWasPresent -or (Test-Path Env:CARGO_ENCODED_RUSTFLAGS) -ne $encodedWasPresent -or ($plainWasPresent -and $env:RUSTFLAGS -ne '') -or ($encodedWasPresent -and $env:CARGO_ENCODED_RUSTFLAGS -ne '')) { throw 'Empty or absent flag variables were not restored.' }
    $env:WAYPOINT_TEST_FLAG_MODE = 'encoded'
    $env:RUSTFLAGS = '-C debuginfo=1'
    $env:CARGO_ENCODED_RUSTFLAGS = '-Copt-level=1'
    & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Test -TestFilter fixture
    if ($env:RUSTFLAGS -cne '-C debuginfo=1' -or $env:CARGO_ENCODED_RUSTFLAGS -cne '-Copt-level=1') { throw 'Caller flags were not restored.' }
    $env:WAYPOINT_TEST_FLAG_MODE = 'fail'
    $env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY = 'caller'
    $failed = $false
    try { & $script -OpenSslRoot $fakeOpenSsl -StaticCrt -Test -TestFilter fixture } catch {
        if ($_.Exception.Message -notmatch 'Cargo test failed') { throw }
        $failed = $true
    }
    if (-not $failed -or $env:RUSTFLAGS -cne '-C debuginfo=1' -or $env:CARGO_ENCODED_RUSTFLAGS -cne '-Copt-level=1') { throw 'Caller flags were not restored after failure.' }
    if ($env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY -cne 'caller') { throw 'The caller browser setting was lost after failure.' }
    if ($env:TEMP -cne $callerTemp -or $env:Path -cne $callerSearchPath -or $env:LIB -cne $callerLib -or
        $env:OPENSSL_DIR -cne 'caller-sdk' -or $env:CARGO_INCREMENTAL -cne '1') { throw 'Build environment leaked after failure.' }
    $customBuild = Join-Path $fixture 'custom-target/debug'
    New-Item -ItemType Directory -Path $customBuild -Force | Out-Null
    $env:WAYPOINT_TEST_ARTIFACT = Join-Path $customBuild 'waypoint_web.exe'
    [IO.File]::WriteAllText($env:WAYPOINT_TEST_ARTIFACT, 'fictional executable')
    $env:WAYPOINT_TEST_FLAG_MODE = 'build'
    $env:WAYPOINT_TEST_EXPECT_CRT = 'caller'
    & $script -OpenSslRoot $fakeOpenSsl
    $customReceipt = Join-Path $customBuild 'waypoint-build.json'
    $record = Get-Content -LiteralPath $customReceipt -Raw | ConvertFrom-Json
    if ($record.static_crt_requested -ne $false) { throw 'Default debug receipt incorrectly recorded static CRT.' }
    if ($record.executable_sha256 -ne (Get-FileHash -LiteralPath $env:WAYPOINT_TEST_ARTIFACT -Algorithm SHA256).Hash.ToLowerInvariant()) { throw 'Receipt does not identify Cargo executable.' }
    if (-not (Test-Path -LiteralPath (Join-Path $customBuild 'libcrypto-fixture.dll') -PathType Leaf)) { throw 'Runtime was not copied beside Cargo executable.' }
    $releaseBuild = Join-Path $fixture 'custom-target/release'
    New-Item -ItemType Directory -Path $releaseBuild -Force | Out-Null
    $env:WAYPOINT_TEST_ARTIFACT = Join-Path $releaseBuild 'waypoint_web.exe'
    [IO.File]::WriteAllText($env:WAYPOINT_TEST_ARTIFACT, 'fictional release executable')
    $customReceipt = Join-Path $releaseBuild 'waypoint-build.json'
    $env:WAYPOINT_TEST_EXPECT_CRT = 'static'
    & $script -OpenSslRoot $fakeOpenSsl -Release
    $record = Get-Content -LiteralPath $customReceipt -Raw | ConvertFrom-Json
    if ($record.static_crt_requested -ne $true) { throw 'Default release receipt did not record static CRT.' }
    if ($env:RUSTFLAGS -cne '-C debuginfo=1' -or $env:CARGO_ENCODED_RUSTFLAGS -cne '-Copt-level=1') { throw 'Release build did not restore caller flags.' }
    $env:WAYPOINT_TEST_EXPECT_CRT = 'caller'
    & $script -OpenSslRoot $fakeOpenSsl -Release -StaticCrt:$false
    $record = Get-Content -LiteralPath $customReceipt -Raw | ConvertFrom-Json
    if ($record.static_crt_requested -ne $false) { throw 'Opt-out build receipt incorrectly recorded static CRT.' }
    $env:WAYPOINT_TEST_FLAG_MODE = 'no-artifact'
    $refused = $false
    try { & $script -OpenSslRoot $fakeOpenSsl } catch {
        if ($_.Exception.Message -notmatch 'did not identify exactly one') { throw }
        $refused = $true
    }
    if (-not $refused) { throw 'Build without Cargo executable was accepted.' }
} finally {
    try {
        Remove-Variable -Scope Global -Name WaypointBuildTestCargoArgs -ErrorAction SilentlyContinue
        if (Test-Path -LiteralPath $fixture) {
            $resolved = (Resolve-Path -LiteralPath $fixture).Path
            if ((Split-Path -Parent $resolved) -ne $target -or -not (Split-Path -Leaf $resolved).StartsWith('waypoint-runtime-fixture-')) { throw 'Refusing to remove an unexpected test directory.' }
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    } finally {
        $testEnvironmentAfter = [Environment]::GetEnvironmentVariables('Process')
        foreach ($key in $testEnvironmentAfter.Keys) {
            if (-not $testEnvironmentBefore.ContainsKey($key)) { Remove-Item -LiteralPath ('Env:' + $key) -ErrorAction SilentlyContinue }
        }
        foreach ($key in $testEnvironmentBefore.Keys) {
            if ([Environment]::GetEnvironmentVariable($key,'Process') -cne $testEnvironmentBefore[$key]) {
                Set-Item -LiteralPath ('Env:' + $key) -Value $testEnvironmentBefore[$key]
            }
        }
    }
}
Write-Host 'Build helper path tests passed.'
