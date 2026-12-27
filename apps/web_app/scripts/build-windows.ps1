param(
    [string]$OpenSslRoot = $env:OPENSSL_DIR,
    [string]$OpenSslInstaller,
    [switch]$Release,
    [switch]$Test,
    [switch]$NoRun,
    [switch]$Clippy,
    [switch]$Workspace,
    [switch]$BrowserLibrary,
    [switch]$StaticCrt,
    [switch]$Ignored,
    [switch]$NoCapture,
    [string]$TestFilter
)
$ErrorActionPreference = 'Stop'
if ($args.Count -gt 0) { throw 'Unexpected build arguments. Use the declared named parameters.' }
if (-not $IsWindows -and $env:OS -ne 'Windows_NT') { throw 'This helper is for Windows builds.' }
if ($Test -and $Clippy) { throw '-Test and -Clippy cannot be used together.' }
if ($NoRun -and (-not $Test -or $TestFilter -or $Ignored -or $NoCapture)) { throw '-NoRun requires -Test without a filter or execution options.' }
if ($Workspace -and -not ($Test -or $Clippy)) { throw '-Workspace requires -Test or -Clippy.' }
if ($BrowserLibrary -and (-not $Test -or $Workspace)) { throw '-BrowserLibrary requires -Test without -Workspace.' }
if ($TestFilter -and -not $Test) { throw '-TestFilter requires -Test.' }
if ($Ignored -and (-not $Test -or -not $TestFilter)) { throw '-Ignored requires -Test and a specific -TestFilter.' }
if ($NoCapture -and -not $Test) { throw '-NoCapture requires -Test.' }
if ($OpenSslInstaller -and $PSBoundParameters.ContainsKey('OpenSslRoot') -and $OpenSslRoot) { throw 'Choose either -OpenSslRoot or -OpenSslInstaller.' }
if (-not $PSBoundParameters.ContainsKey('StaticCrt')) { $StaticCrt = [bool]$Release }
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
if ($OpenSslInstaller) {
    New-Item -ItemType Directory -Path (Join-Path $repo 'target') -Force | Out-Null
    $OpenSslRoot = & (Join-Path $PSScriptRoot 'provision-openssl.ps1') -TargetRoot (Join-Path $repo 'target') -InstallerPath $OpenSslInstaller
}
if (-not $OpenSslRoot) {
    # Host installations never silently select the default SDK. Explicit paths
    # remain available; otherwise provision/reuse our exact verified SDK.
    New-Item -ItemType Directory -Path (Join-Path $repo 'target') -Force | Out-Null
    $OpenSslRoot = & (Join-Path $PSScriptRoot 'provision-openssl.ps1') -TargetRoot (Join-Path $repo 'target')
}
if (-not (Test-Path -LiteralPath $OpenSslRoot -PathType Container)) { throw "OpenSSL directory does not exist: $OpenSslRoot" }
$root = (Resolve-Path -LiteralPath $OpenSslRoot).Path
$include = Join-Path $root 'include'
if (-not (Test-Path -LiteralPath (Join-Path $include 'openssl/ssl.h'))) { throw 'OpenSSL headers were not found. Supply -OpenSslRoot with an OpenSSL developer installation.' }
$lib = @('lib/VC/x64/MD','lib/x64','lib') | ForEach-Object { Join-Path $root $_ } | Where-Object { Test-Path -LiteralPath (Join-Path $_ 'libcrypto.lib') } | Select-Object -First 1
if (-not $lib) { throw 'The x64 OpenSSL import library libcrypto.lib was not found.' }
$dlls = @(Get-ChildItem -LiteralPath (Join-Path $root 'bin') -Filter 'libcrypto*.dll' -File)
if ($dlls.Count -ne 1) { throw 'Expected exactly one libcrypto DLL in OpenSSL bin. Choose a single compatible developer installation.' }
function Set-PreferredSearchPath([string]$Current, [string]$Preferred) {
    <#
    .SYNOPSIS
    Put the preferred build directory first without retaining its duplicate entries.
    .PARAMETER Current
    Existing search path text.
    .PARAMETER Preferred
    Reviewed directory to put first.
    .OUTPUTS
    Updated search path text.
    #>
    $separator = [IO.Path]::PathSeparator
    $key = $Preferred.TrimEnd([char[]]'\/')
    $remaining = @($Current -split [regex]::Escape([string]$separator) | Where-Object {
        -not [string]::Equals($_.TrimEnd([char[]]'\/'), $key, [StringComparison]::OrdinalIgnoreCase)
    })
    if (-not $Current) { return $Preferred }
    return (@($Preferred) + $remaining) -join $separator
}
function Get-StaticCrtFlags([string]$Encoded, [string]$Plain) {
    <#
    .SYNOPSIS
    Append the static CRT compilation option to the active Rust flag representation.
    .PARAMETER Encoded
    Existing encoded Cargo flags.
    .PARAMETER Plain
    Existing plain Rust flags.
    .OUTPUTS
    Mapping of encoded and plain flag values.
    #>
    if ($Encoded) {
        return @{ Encoded = $Encoded + ([char]0x1f).ToString() + '-Ctarget-feature=+crt-static'; Plain = $Plain }
    }
    if ($Plain) { return @{ Encoded = $Encoded; Plain = $Plain + ' -C target-feature=+crt-static' } }
    return @{ Encoded = $Encoded; Plain = '-C target-feature=+crt-static' }
}
function Install-OpenSslRuntime([string]$Source, [string]$Destination, [string]$ReceiptPath, [string]$Profile) {
    <#
    .SYNOPSIS
    Copy or replace only the reviewed OpenSSL build runtime, retaining the prior verified bytes.
    .PARAMETER Source
    Verified OpenSSL DLL path.
    .PARAMETER Destination
    Build output DLL path.
    .PARAMETER ReceiptPath
    Previous exact build receipt.
    .PARAMETER Profile
    Current recorded build profile.
    .OUTPUTS
    None. Copies the runtime or preserves and reports a conflicting destination.
    #>
    $newHash = (Get-FileHash -LiteralPath $Source -Algorithm SHA256).Hash.ToLowerInvariant()
    if (-not (Test-Path -LiteralPath $Destination)) {
        Copy-Item -LiteralPath $Source -Destination $Destination -ErrorAction Stop
        return
    }
    $oldHash = (Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($oldHash -eq $newHash) { return }
    if (-not (Test-Path -LiteralPath $ReceiptPath -PathType Leaf)) { throw "A different DLL exists at $Destination without a build receipt; inspect it before replacing it." }
    try { $previous = Get-Content -LiteralPath $ReceiptPath -Raw | ConvertFrom-Json } catch { throw 'The previous build receipt is invalid; the existing DLL was not replaced.' }
    if ($previous.profile -ne $Profile -or $previous.openssl_dll -ne (Split-Path -Leaf $Destination) -or $previous.openssl_sha256 -ne $oldHash) {
        throw "The previous build receipt does not identify the existing DLL at $Destination; it was not replaced."
    }
    $backupDir = Join-Path (Split-Path -Parent $Destination) 'waypoint-openssl-backups'
    New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
    $backup = Join-Path $backupDir ($oldHash + '-' + [guid]::NewGuid() + '-' + (Split-Path -Leaf $Destination))
    $temporary = $Destination + '.new-' + [guid]::NewGuid()
    [IO.File]::Copy($Source, $temporary, $false)
    if ((Get-FileHash -LiteralPath $temporary -Algorithm SHA256).Hash -ne $newHash) { throw "The staged OpenSSL runtime is damaged; it remains at $temporary." }
    if ((Get-FileHash -LiteralPath $Destination -Algorithm SHA256).Hash -ne $oldHash) { throw "The existing OpenSSL runtime changed during the build; the staged file remains at $temporary." }
    [IO.File]::Replace($temporary, $Destination, $backup)
}
$buildVariables = @(
    'OPENSSL_DIR', 'OPENSSL_INCLUDE_DIR', 'OPENSSL_LIB_DIR', 'LIB', 'PATH',
    'CARGO_BUILD_JOBS', 'CARGO_INCREMENTAL', 'RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS',
    'WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY', 'TEMP', 'TMP'
)
$original = @{}
foreach ($key in $buildVariables) {
    # Windows variable lookup ignores case (Path vs PATH). The dictionary
    # from GetEnvironmentVariables can be case-sensitive.
    $current = [Environment]::GetEnvironmentVariable($key, 'Process')
    if ($null -ne $current) { $original[$key] = $current }
}
Push-Location $repo
try {
    $env:OPENSSL_DIR = $root
    $env:OPENSSL_INCLUDE_DIR = $include
    $env:OPENSSL_LIB_DIR = $lib
    $env:LIB = Set-PreferredSearchPath $env:LIB $lib
    $env:PATH = Set-PreferredSearchPath $env:PATH (Join-Path $root 'bin')
    if (-not $env:CARGO_BUILD_JOBS) { $env:CARGO_BUILD_JOBS = '1' }
    if (-not $env:CARGO_INCREMENTAL) { $env:CARGO_INCREMENTAL = '0' }

    # Keep compiler scratch on the work drive. Preserve explicitly selected
    # private directories, including per-rehearsal isolation.
    $defaultTemp = Join-Path ([Environment]::GetFolderPath('LocalApplicationData')) 'Temp'
    foreach ($key in 'TEMP', 'TMP') {
        $current = $original[$key]
        if (-not $current -or $current.TrimEnd([char[]]'\/') -eq $defaultTemp) {
            $scratch = [IO.Directory]::CreateDirectory((Join-Path $repo 'target/build-temp'))
            if ($scratch.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Unexpected build scratch link.' }
            Set-Item -LiteralPath "Env:$key" -Value $scratch.FullName
        }
    }
    if ($StaticCrt) {
        $staticFlags = Get-StaticCrtFlags $env:CARGO_ENCODED_RUSTFLAGS $env:RUSTFLAGS
        if ($env:CARGO_ENCODED_RUSTFLAGS) {
            $env:CARGO_ENCODED_RUSTFLAGS = $staticFlags.Encoded
        } else {
            # Even an empty encoded variable overrides plain RUSTFLAGS.
            Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue
            $env:RUSTFLAGS = $staticFlags.Plain
        }
    }
    if ($Test) { $env:WAYPOINT_ISOLATED_BROWSER_TESTS_ONLY = '1' }
    $operation = if ($Test) { 'test' } elseif ($Clippy) { 'clippy' } else { 'build' }
    $cargoArgs = if ($Workspace) { @($operation,'--workspace') }
        elseif ($BrowserLibrary) { @($operation,'-p','waypoint_browser','--lib') }
        else { @($operation,'-p','waypoint_web') }
    if ($Release) { $cargoArgs += '--release' }
    if ($TestFilter) { $cargoArgs += $TestFilter }
    if ($NoRun) { $cargoArgs += '--no-run' }
    if ($Clippy) { $cargoArgs += @('--all-targets', '--', '-D', 'warnings') }
    if ($Ignored -or $NoCapture) {
        $cargoArgs += '--'
        if ($Ignored) { $cargoArgs += @('--ignored', '--test-threads=1') }
        if ($NoCapture) { $cargoArgs += '--nocapture' }
    }
    $artifactPaths = @()
    if ($operation -eq 'build') {
        # Cargo identifies the actual executable even with a custom target
        # directory or target triple. Never stamp a stale default-path binary.
        $cargoArgs += '--message-format=json-render-diagnostics'
        $artifactPaths = @(& cargo @cargoArgs | ForEach-Object {
            $record = $_ | ConvertFrom-Json -ErrorAction Stop
            if ($record.reason -eq 'compiler-message' -and $record.message.rendered) { Write-Host $record.message.rendered }
            if ($record.reason -eq 'compiler-artifact' -and $record.target.name -eq 'waypoint_web' -and $record.target.kind -contains 'bin' -and $record.executable) { $record.executable }
        })
    } else {
        & cargo @cargoArgs
    }
    if ($LASTEXITCODE -ne 0) { throw "Cargo $operation failed ($LASTEXITCODE)." }
    if ($Test) {
        if ($NoRun) { Write-Host 'Smart Jobseeker test executables compiled; no tests were run.' }
        else { Write-Host 'Smart Jobseeker tests completed using the configured SQLCipher runtime.' }
        return
    }
    if ($Clippy) { Write-Host "Smart Jobseeker lint completed using the configured SQLCipher runtime."; return }
    $profile = if ($Release) { 'release' } else { 'debug' }
    if ($artifactPaths.Count -ne 1) { throw 'Cargo did not identify exactly one Smart Jobseeker executable; no receipt was written.' }
    $executable = [IO.Path]::GetFullPath([string]$artifactPaths[0])
    if ((Split-Path -Leaf $executable) -ne 'waypoint_web.exe' -or -not (Test-Path -LiteralPath $executable -PathType Leaf)) { throw 'Cargo returned an unexpected executable path; no receipt was written.' }
    $buildDirectory = Split-Path -Parent $executable
    if ((Split-Path -Leaf $buildDirectory) -ne $profile) { throw 'Cargo returned an unexpected build profile; no receipt was written.' }
    $destination = Join-Path $buildDirectory $dlls[0].Name
    Install-OpenSslRuntime $dlls[0].FullName $destination (Join-Path $buildDirectory 'waypoint-build.json') $profile
    $buildReceipt = @{
        profile = $profile
        sqlcipher = $true
        static_crt_requested = [bool]$StaticCrt
        openssl_root = $root
        executable_sha256 = (Get-FileHash -LiteralPath $executable -Algorithm SHA256).Hash.ToLowerInvariant()
        openssl_dll = $dlls[0].Name
        openssl_sha256 = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
        cargo_lock_sha256 = (Get-FileHash -LiteralPath (Join-Path $repo 'Cargo.lock') -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $buildReceipt | ConvertTo-Json | Set-Content -Encoding UTF8 -LiteralPath (Join-Path $buildDirectory 'waypoint-build.json')
    Write-Host "Built $executable with SQLCipher; its OpenSSL runtime is beside it."
} finally {
    Pop-Location
    foreach ($key in $buildVariables) {
        if ($original.ContainsKey($key)) {
            Set-Item -LiteralPath "Env:$key" -Value $original[$key]
        } else {
            Remove-Item -LiteralPath "Env:$key" -ErrorAction SilentlyContinue
        }
    }
}
