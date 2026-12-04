<#
.SYNOPSIS
Runs the per-user install flow in a new local profile on a disposable Windows VM.
.PARAMETER WithCpuTools
Includes and exercises the packaged Chromium and document converter alongside
the PDF tools present in every package.
.PARAMETER PreviousPackagePath
Path to the earlier development ZIP. If supplied, tests replacement of that
install and opens its encrypted workspace with the candidate. WithCpuTools
requires both packages to include Chromium and LibreOffice.
.PARAMETER OfflinePdfSetup
Blocks HTTPS for an isolated copy of the installed program and qualifies PDF
setup failure, restart and recovery from the packaged tools.
.OUTPUTS
A JSON receipt for installation or upgrade, application recovery, and cleanup
of the disposable account and profile. Requires an administrator on the test VM.
#>
[CmdletBinding()]
param([switch]$WithCpuTools, [string]$PreviousPackagePath, [switch]$OfflinePdfSetup)
$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'This installer qualification requires Windows.' }
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Creating the disposable local account requires an administrator on the test VM.'
}
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$id = [guid]::NewGuid().ToString('N')
$build = Join-Path $repo "target/standard-user-$id"
$stage = Join-Path ([Environment]::GetFolderPath('CommonApplicationData')) "SmartJobseekerTest-$id"
$account = $null
$result = $null
$offlineRule = $null
$ownedDirectories = [Collections.Generic.List[string]]::new()

function Grant-DirectoryAccess($Path, $Sid, $Rights) {
    <#
    .SYNOPSIS
    Grants the disposable account access to one owned qualification folder.
    .PARAMETER Path
    Prepared folder that will receive the inherited access rule.
    .PARAMETER Sid
    Identity of the disposable standard account.
    .PARAMETER Rights
    File permissions needed for this folder and its staged contents.
    .OUTPUTS
    None. Updates the access rules on the folder.
    #>
    $acl = Get-Acl -LiteralPath $Path
    $rule = [Security.AccessControl.FileSystemAccessRule]::new($Sid, $Rights,
        'ContainerInherit, ObjectInherit', 'None', 'Allow')
    $acl.AddAccessRule($rule)
    Set-Acl -LiteralPath $Path -AclObject $acl
}

try {
    foreach ($directory in @($build, $stage)) {
        New-Item -ItemType Directory -Path $directory | Out-Null
        $ownedDirectories.Add($directory)
    }
    $bundle = Join-Path $build 'qualification.zip'
    $packageArguments = @('-B', (Join-Path $PSScriptRoot 'package-windows.py'), '--release', '--no-llama-cpp', '--output', $bundle)
    if (-not $WithCpuTools) { $packageArguments += @('--no-chromium', '--no-libreoffice') }
    python @packageArguments
    if ($LASTEXITCODE -ne 0) { throw 'Could not assemble the Windows package.' }
    $expectedHash = (Get-FileHash -LiteralPath $bundle -Algorithm SHA256).Hash
    $stagedBundle = Join-Path $stage 'qualification.zip'
    Move-Item -LiteralPath $bundle -Destination $stagedBundle
    $stagedPrevious = $null
    $expectedPreviousHash = $null
    if ($PreviousPackagePath) {
        $original = (Resolve-Path -LiteralPath $PreviousPackagePath).Path
        $stagedPrevious = Join-Path $stage 'previous-qualification.zip'
        $expectedPreviousHash = (Get-FileHash -LiteralPath $original -Algorithm SHA256).Hash
        Copy-Item -LiteralPath $original -Destination $stagedPrevious
    }

    # The second account only needs the public qualification drivers and its own scratch space.
    $paths = @(':(top,glob)tools/*.py', 'apps/web_app/scripts/qualify-installed-workspace.ps1', 'apps/web_app/tests/fictional-annotation-page.pdf')
    if ($WithCpuTools) {
        $paths += @('apps/web_app/scripts/qualify-layout.cjs', 'apps/web_app/web',
            'apps/web_app/tests/fictional-styled-document.png', 'apps/web_app/src/runtime_setup_smoke.py')
    }
    $files = @(git -C $repo ls-files -- @paths)
    if ($LASTEXITCODE -ne 0 -or -not $files.Contains('tools/qualify_workspace_backup.py')) { throw 'Qualification drivers unavailable.' }
    foreach ($file in $files) {
        $destination = Join-Path $stage $file
        [IO.Directory]::CreateDirectory((Split-Path -Parent $destination)) | Out-Null
        [IO.File]::Copy((Join-Path $repo $file), $destination)
    }
    $target = [IO.Directory]::CreateDirectory((Join-Path $stage 'target')).FullName
    if ($WithCpuTools) {
        $modules = [IO.Directory]::CreateDirectory((Join-Path $target 'layout-qa/node_modules')).FullName
        Copy-Item -LiteralPath (Join-Path $repo 'target/layout-qa/node_modules/playwright-core') -Destination $modules -Recurse
        $node = (Get-Command node.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
        $driverNode = Join-Path $stage 'node.exe'
        [IO.File]::Copy($node, $driverNode)
    }
    $password = ConvertTo-SecureString (([Convert]::ToBase64String([Security.Cryptography.RandomNumberGenerator]::GetBytes(36))) + 'aA!2') -AsPlainText -Force
    $account = New-LocalUser -Name ('sjsqa' + $id.Substring(0,12)) -Password $password -Description 'Smart Jobseeker installer test'
    $users = Get-LocalGroup -SID 'S-1-5-32-545'
    if (-not (@(Get-LocalGroupMember -Group $users).SID.Value -contains $account.SID.Value)) {
        Add-LocalGroupMember -Group $users -Member $account
    }
    Grant-DirectoryAccess $stage $account.SID 'ReadAndExecute'
    Grant-DirectoryAccess $target $account.SID 'Modify'

    if ($OfflinePdfSetup) {
        if (@(Get-NetFirewallProfile -PolicyStore ActiveStore | Where-Object Enabled -ne 'True').Count) {
            throw 'The offline PDF setup fixture requires active Windows Firewall profiles.'
        }
        $fixtureProgram = Join-Path $target 'offline-pdf/SmartJobseeker.exe'
        $offlineRule = "SmartJobseeker-qualification-$id"
        New-NetFirewallRule -Name $offlineRule -DisplayName $offlineRule -Program $fixtureProgram `
            -Direction Outbound -Action Block -Protocol TCP -RemotePort 443 -Profile Any | Out-Null
        $active = Get-NetFirewallRule -PolicyStore ActiveStore -Name $offlineRule
        if ($active.Enabled -ne 'True' -or $active.Action -ne 'Block') {
            throw 'The isolated PDF setup HTTPS block is unavailable.'
        }
    }

    $start = [Diagnostics.ProcessStartInfo]::new((Join-Path $PSHOME 'pwsh.exe'))
    $start.WorkingDirectory = $stage
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.UserName = $account.Name
    $start.Domain = $env:COMPUTERNAME
    $start.Password = $password
    $start.LoadUserProfile = $true
    $start.RedirectStandardOutput = $true
    $start.RedirectStandardError = $true
    $driver = Join-Path $stage 'apps/web_app/scripts/qualify-installed-workspace.ps1'
    foreach ($argument in @('-NoLogo', '-NoProfile', '-NonInteractive', '-File', $driver,
            '-PackagePath', $stagedBundle, '-ExpectedStandardUserSid', $account.SID.Value)) {
        $start.ArgumentList.Add($argument)
    }
    if ($WithCpuTools) {
        foreach ($argument in @('-WithCpuTools', '-QualificationNode', $driverNode)) { $start.ArgumentList.Add($argument) }
    }
    if ($stagedPrevious) {
        foreach ($argument in @('-PreviousPackagePath', $stagedPrevious)) { $start.ArgumentList.Add($argument) }
    }
    if ($OfflinePdfSetup) { $start.ArgumentList.Add('-OfflinePdfSetup') }
    $process = [Diagnostics.Process]::Start($start)
    try {
        $stdout = $process.StandardOutput.ReadToEndAsync()
        $stderr = $process.StandardError.ReadToEndAsync()
        $timeoutMs = if ($WithCpuTools) { 720000 } else { 480000 }
        if (-not $process.WaitForExit($timeoutMs)) {
            $process.Kill($true)
            $process.WaitForExit()
            throw 'The standard-user install and restore exceeded the qualification time budget.'
        }
        if ($process.ExitCode -ne 0) { throw "The standard-user qualification failed. $($stderr.Result)" }
        $receipt = @($stdout.Result -split '\r?\n' | Where-Object { $_.StartsWith('{') }) | Select-Object -Last 1
        $result = $receipt | ConvertFrom-Json
        if (-not $result -or $result.administrator -ne $false -or -not $result.default_install_and_shortcut -or
            $result.bundle_sha256 -ne $expectedHash -or -not $result.uninstalled) {
            throw 'The returned receipt does not identify a completed standard-user install.'
        }
        if ($stagedPrevious) {
            if (-not $result.upgraded -or $result.previous_bundle_sha256 -ne $expectedPreviousHash -or
                $result.restored.original_binary_sha256 -eq $result.restored.binary_sha256) {
                throw 'The receipt does not identify the standard-user upgrade and predecessor.'
            }
            if ($WithCpuTools -and (-not $result.previous_cpu_tool_sha256 -or
                $result.previous_cpu_tool_sha256.'dependencies/chromium/chrome-headless-shell.exe' -notmatch '^[a-f0-9]{64}$' -or
                $result.previous_cpu_tool_sha256.'dependencies/libreoffice/program/soffice.com' -notmatch '^[a-f0-9]{64}$')) {
                throw 'The upgrade receipt is missing the retained predecessor CPU tools.'
            }
        } elseif (-not $result.repaired) {
            throw 'The standard-user install did not verify repair.'
        }
        if ($WithCpuTools -and (-not $result.restored.installed_cpu_tools.document.rendered -or
            -not $result.restored.installed_cpu_tools.browser_path_verified -or
            -not $result.restored.installed_cpu_tools.bundled_pdf_setup_verified -or $result.viewport.flow -ne 'viewport')) {
            throw 'The standard-user receipt is missing the installed browser or document result.'
        }
        if ($OfflinePdfSetup -and (-not $result.offline_pdf_setup.retryable_failure -or
            -not $result.offline_pdf_setup.clean_failed_setup -or -not $result.offline_pdf_setup.reused_packaged_python -or
            $result.offline_pdf_setup.executable_sha256 -ne $result.restored.binary_sha256)) {
            throw 'The standard-user receipt is missing the isolated offline PDF setup result.'
        }
    } finally { $process.Dispose() }
} finally {
    try {
        if ($account) {
            try {
                $filter = "SID='$($account.SID.Value)'"
                $deadline = [Diagnostics.Stopwatch]::StartNew()
                $profile = Get-CimInstance Win32_UserProfile -Filter $filter
                while ($profile.Loaded -and $deadline.Elapsed.TotalSeconds -lt 20) {
                    Start-Sleep -Milliseconds 250
                    $profile = Get-CimInstance Win32_UserProfile -Filter $filter
                }
                if ($profile.Loaded -or $profile.Special) { throw 'The disposable profile is still in use or is a special profile.' }
                if ($profile) { $profile | Remove-CimInstance }
                if (Get-CimInstance Win32_UserProfile -Filter $filter) { throw 'The disposable profile remained after cleanup.' }
            } finally { Remove-LocalUser -SID $account.SID }
        }
    } finally {
        try {
            if ($offlineRule) {
                $rule = Get-NetFirewallRule -Name $offlineRule -ErrorAction SilentlyContinue
                if ($rule) { $rule | Remove-NetFirewallRule }
                if (Get-NetFirewallRule -PolicyStore ActiveStore -Name $offlineRule -ErrorAction SilentlyContinue) {
                    throw 'The isolated PDF setup HTTPS block remained after cleanup.'
                }
            }
        } finally {
            foreach ($directory in $ownedDirectories) {
                if (Test-Path -LiteralPath $directory) { Remove-Item -LiteralPath $directory -Recurse -Force }
            }
            if ($password) { $password.Dispose() }
        }
    }
}
if (Get-LocalUser -SID $account.SID -ErrorAction SilentlyContinue) { throw 'The disposable account remained after cleanup.' }
$result | Add-Member -NotePropertyName disposable_profile_removed -NotePropertyValue $true
$result | Add-Member -NotePropertyName disposable_account_removed -NotePropertyValue $true
if ($OfflinePdfSetup) { $result.offline_pdf_setup | Add-Member -NotePropertyName https_rule_removed -NotePropertyValue $true }
$result | ConvertTo-Json -Depth 10 -Compress
