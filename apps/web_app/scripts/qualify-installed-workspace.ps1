<#
.SYNOPSIS
Exercises the compiled program and bundled PDF tools in a disposable install.
.PARAMETER WithCpuTools
Requires the packaged Chromium and document tools. Checks the installed
browser viewport matrix and verifies conversion, extraction, preview and
reviewed PDF and DOCX editing.
.PARAMETER PackagePath
Path to a prepared Windows package ZIP. With no path, builds a disposable
package from the current compiled source.
.PARAMETER ExpectedStandardUserSid
SID of the disposable standard account. When given, checks the account's
default installation directory and Start Menu shortcut instead of a custom path.
.PARAMETER QualificationNode
Path to the Node executable for the viewport matrix. When omitted, uses the
Node executable available before the test restricts the child process PATH.
.PARAMETER PreviousPackagePath
An earlier development ZIP. Installs it first, verifies the upgrade, and seeds
the backup with the retained earlier executable.
.PARAMETER OfflinePdfSetup
Runs the isolated PDF setup fixture after installation. Its program path must
already have the outbound HTTPS block established by the standard-user driver.
.PARAMETER ReviewedExportTestExecutable
Compiled test binary from the current source. With CpuTools, runs the reviewed
export fixture against the installed Office and PDF tools with private scratch data.
.OUTPUTS
A JSON receipt identifying the package, program, repaired installation,
restored workspace, viewport coverage, optional reviewed export and uninstall.
The script removes its scratch directory on exit.
#>
param([switch]$WithCpuTools, [string]$PackagePath, [string]$ExpectedStandardUserSid,
      [string]$QualificationNode, [string]$PreviousPackagePath, [switch]$OfflinePdfSetup,
      [string]$ReviewedExportTestExecutable)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Installed workspace qualification requires Windows.' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$target = (Resolve-Path -LiteralPath (Join-Path $repo 'target')).Path
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
$principal = [Security.Principal.WindowsPrincipal]::new($identity)
$administrator = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ($ExpectedStandardUserSid -and ($identity.User.Value -ne $ExpectedStandardUserSid -or
    $administrator -or $identity.Groups.Value -contains 'S-1-5-32-544')) {
    throw 'The installer must run as the designated standard user.'
}
if ($OfflinePdfSetup -and -not $ExpectedStandardUserSid) { throw 'Offline PDF setup requires the isolated standard-user driver.' }
if ($ReviewedExportTestExecutable -and -not $WithCpuTools) { throw 'Reviewed export qualification requires WithCpuTools.' }
$reviewedExportTest = if ($ReviewedExportTestExecutable) {
    (Resolve-Path -LiteralPath $ReviewedExportTestExecutable).Path
}
$nodePath = if ($WithCpuTools -and $QualificationNode) {
    (Resolve-Path -LiteralPath $QualificationNode).Path
} elseif ($WithCpuTools) {
    (Get-Command node.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
}
$scratch = Join-Path $target ('installed-workspace-' + [guid]::NewGuid().ToString('N'))
$bundle = if ($PackagePath) { (Resolve-Path -LiteralPath $PackagePath).Path } else { Join-Path $scratch 'qualification.zip' }
$extracted = Join-Path $scratch 'Extracted package'
$priorBundle = if ($PreviousPackagePath) { (Resolve-Path -LiteralPath $PreviousPackagePath).Path }
$priorExtracted = Join-Path $scratch 'Previous package'
$installed = Join-Path $scratch ('Smart Jobseeker ' + [char]0x00e9)
$installOptions = @{ InstallDirectory = $installed; NoShortcut = $true }
$shortcut = $null
if ($ExpectedStandardUserSid) {
    $local = [Environment]::GetFolderPath('LocalApplicationData')
    if (-not $local -or $local -ne $env:LOCALAPPDATA) { throw 'The standard user profile was not loaded.' }
    $installed = [IO.Path]::GetFullPath((Join-Path $local 'Programs/Smart Jobseeker'))
    $shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Smart Jobseeker.lnk'
    if ((Test-Path -LiteralPath $installed) -or (Test-Path -LiteralPath $shortcut)) {
        throw 'The disposable profile already contains the program or its shortcut.'
    }
    $installOptions = @{}
}
$program = Join-Path $installed 'SmartJobseeker.exe'
$installer = Join-Path $extracted 'install.ps1'
$backupQualifier = Join-Path $repo 'tools/qualify_workspace_backup.py'
$previousPath = $env:PATH

function Get-VerifiedCpuToolHashes($Directory, $Manifest) {
    <#
    .SYNOPSIS
    Verifies the Chromium and Office entry points against a package manifest.
    .PARAMETER Directory
    Installed program directory or retained copy after replacement.
    .PARAMETER Manifest
    Parsed manifest for the package originally installed at that directory.
    .OUTPUTS
    The verified SHA-256 values keyed by the executable paths relative to Directory.
    #>
    $browser = 'dependencies/chromium/chrome-headless-shell.exe'
    $office = 'dependencies/libreoffice/program/soffice.com'
    $expected = @{
        $browser = $Manifest.chromium_files.$browser
        $office = $Manifest.libreoffice_files.$office
    }
    foreach ($path in $expected.Keys) {
        $file = Join-Path $Directory $path
        if ($expected[$path] -notmatch '^[a-f0-9]{64}$' -or
            -not (Test-Path -LiteralPath $file -PathType Leaf) -or
            (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ne $expected[$path]) {
            throw "The installed CPU tool differs from its package: $path"
        }
    }
    return $expected
}

New-Item -ItemType Directory -Path $scratch | Out-Null
try {
    if (-not $PackagePath) {
        $packageArguments = @('-B', (Join-Path $PSScriptRoot 'package-windows.py'), '--release', '--output', $bundle, '--no-llama-cpp')
        if (-not $WithCpuTools) { $packageArguments += @('--no-chromium', '--no-libreoffice') }
        python @packageArguments
        if ($LASTEXITCODE -ne 0) { throw "Package assembly failed ($LASTEXITCODE)." }
    }
    $bundleHash = (Get-FileHash -LiteralPath $bundle -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.Compression.ZipFile]::ExtractToDirectory($bundle, $extracted)
    $manifestPath = Join-Path $extracted 'app/package-manifest.json'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json

    $priorBundleHash = $null
    $priorCpuToolHashes = $null
    $priorProgramHash = $manifest.executable_sha256
    if ($priorBundle) {
        $priorBundleHash = (Get-FileHash -LiteralPath $priorBundle -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($priorBundleHash -eq $bundleHash) { throw 'Upgrade qualification requires two different packages.' }
        [IO.Compression.ZipFile]::ExtractToDirectory($priorBundle, $priorExtracted)
        $priorManifest = Get-Content -LiteralPath (Join-Path $priorExtracted 'app/package-manifest.json') -Raw | ConvertFrom-Json
        $priorProgramHash = $priorManifest.executable_sha256
        & (Join-Path $priorExtracted 'install.ps1') @installOptions
        if ((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash -ne $priorProgramHash) {
            throw 'The installed predecessor differs from its package.'
        }
        if ($shortcut -and -not (Test-Path -LiteralPath $shortcut -PathType Leaf)) {
            throw 'The predecessor did not create its Start Menu shortcut.'
        }
        if ($WithCpuTools) {
            $priorCpuToolHashes = Get-VerifiedCpuToolHashes $installed $priorManifest
        }
        & $installer @installOptions -UpgradeFrom $priorExtracted
    } else {
        & $installer @installOptions
    }
    if ((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash -ne $manifest.executable_sha256) {
        throw 'The installed program differs from the package.'
    }
    if ($shortcut) {
        if (-not (Test-Path -LiteralPath $shortcut -PathType Leaf)) { throw 'Missing Start Menu shortcut.' }
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut($shortcut)
        if ($link.TargetPath -ne $program -or $link.WorkingDirectory -ne $installed) {
            throw 'The Start Menu shortcut does not open the installed program.'
        }
    }
    $env:PATH = (Join-Path $env:SystemRoot 'System32') + [IO.Path]::PathSeparator + $env:SystemRoot
    $python = Join-Path $installed 'dependencies/python/python.exe'
    $fixture = Join-Path $PSScriptRoot '../tests/fictional-annotation-page.pdf'
    $probe = @'
import sys
from contextlib import closing
from pathlib import Path
import PIL
import pypdf
import pypdfium2

root = Path(sys.executable).resolve().parent
if not all(Path(module.__file__).resolve().is_relative_to(root) for module in (PIL, pypdf, pypdfium2)):
    raise RuntimeError('A PDF tool loaded from outside the installed Python tree')
reader = pypdf.PdfReader(sys.argv[1])
with pypdfium2.PdfDocument(sys.argv[1]) as document:
    if len(reader.pages) != 2 or len(document) != 2:
        raise RuntimeError('The fixture did not open as two pages')
    for index, parsed in enumerate(reader.pages):
        with closing(document[index]) as page, closing(page.render(scale=1)) as rendered, rendered.to_pil() as image:
            expected_size = (int(parsed.mediabox.width), int(parsed.mediabox.height))
            if image.size != expected_size:
                raise RuntimeError('The rendered and parsed page sizes differ')
'@
    $probePath = Join-Path $scratch 'pdf-probe.py'
    [IO.File]::WriteAllText($probePath, $probe, [Text.UTF8Encoding]::new($false))
    & $python -B -I $probePath $fixture
    if ($LASTEXITCODE -ne 0) { throw "Installed PDF tools failed ($LASTEXITCODE)." }

    if (-not $priorBundle) { & $installer @installOptions -Repair }
    $previous = @(Get-ChildItem -LiteralPath (Split-Path -Parent $installed) -Filter '.smart-jobseeker-install-*' -Directory -Force)
    if ($previous.Count -ne 1) { throw 'One previous program directory should remain after replacing the program.' }
    $previousProgram = Join-Path $previous[0].FullName 'previous/SmartJobseeker.exe'
    if ((Get-FileHash -LiteralPath $previousProgram -Algorithm SHA256).Hash -ne $priorProgramHash) {
        throw 'The retained program differs from the original installation.'
    }
    $repairRecovery = $null
    if (-not $priorBundle) {
        # Reverse the completed publication rename to reproduce the recoverable
        # directory state between the two renames, using the unmodified installer.
        $repairFolder = $previous[0].FullName
        $staged = Join-Path $repairFolder 'app'
        [IO.Directory]::Move($installed, $staged)
        if ((Test-Path -LiteralPath $installed) -or
            -not (Test-Path -LiteralPath (Join-Path $repairFolder 'repair.json') -PathType Leaf)) {
            throw 'The fixture did not reproduce the interrupted repair state.'
        }
        & $installer @installOptions -RestoreFrom $repairFolder
        if ((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash -ne $priorProgramHash -or
            (Test-Path -LiteralPath $previousProgram)) {
            throw 'The interrupted repair did not recover the original program.'
        }
        if ($shortcut -and (-not (Test-Path -LiteralPath $shortcut -PathType Leaf) -or
            $shell.CreateShortcut($shortcut).TargetPath -ne $program)) {
            throw 'The interrupted repair lost the original Start Menu shortcut.'
        }
        $restoredCpuTools = if ($WithCpuTools) { Get-VerifiedCpuToolHashes $installed $manifest }
        $previousProgram = Join-Path $staged 'SmartJobseeker.exe'
        $repairRecovery = @{ installed_program_sha256 = $priorProgramHash; restored_cpu_tools = $restoredCpuTools;
            staged_replacement_preserved = $true; default_shortcut_preserved = [bool]$shortcut }
    }
    $recoveryArguments = @('-B', '-E', '-s', $backupQualifier, '--executable', $program, '--large-packet')
    if ($WithCpuTools) { $recoveryArguments += '--with-installed-cpu-tools' }
    if ($priorBundle) { $recoveryArguments += @('--previous-executable', $previousProgram) }
    $observation = & $python @recoveryArguments
    if ($LASTEXITCODE -ne 0) { throw "Installed workspace recovery failed ($LASTEXITCODE)." }
    $restored = $observation | ConvertFrom-Json
    if ($restored.binary_sha256 -ne $manifest.executable_sha256 -or
        $restored.original_binary_sha256 -ne $priorProgramHash -or $restored.database -ne 'SQLCipher and DPAPI') {
        throw 'The recovery result does not identify the packaged encrypted executable.'
    }
    $offline = $null
    if ($OfflinePdfSetup) {
        $offlineQualifier = Join-Path $repo 'tools/qualify_offline_pdf_setup.py'
        $offlineRoot = Join-Path $target 'offline-pdf'
        $offlineOutput = & $python -B -E -s $offlineQualifier --installed-program $program --fixture-root $offlineRoot
        if ($LASTEXITCODE -ne 0) { throw "Isolated PDF setup qualification failed ($LASTEXITCODE)." }
        $offline = $offlineOutput | ConvertFrom-Json
    }
    $viewport = $null
    $reviewedExport = $null
    if ($WithCpuTools) {
        $documentProof = $restored.installed_cpu_tools.document
        if (-not $documentProof.rendered -or $documentProof.preview_pages -ne 1 -or -not $documentProof.preview_replayed -or
            ($documentProof.extraction_modes -join ',') -ne 'normal,layout' -or
            (-not $priorBundle -and -not $documentProof.unchanged_after_restore) -or
            -not $restored.installed_cpu_tools.browser_path_verified -or
            -not $restored.installed_cpu_tools.bundled_pdf_setup_verified) {
            throw 'The recovery result is missing the installed CPU tools checks.'
        }
        $edits = $restored.installed_cpu_tools.reviewed_template_edits
        foreach ($format in @('docx', 'pdf')) {
            $edit = $edits.$format
            if (-not $edit.original_unchanged -or -not $edit.terminal_replayed -or
                $edit.outputs.pdf -notmatch '^[a-f0-9]{64}$') {
                throw "The installed $format edit receipt is incomplete."
            }
        }
        if ($edits.docx.outputs.docx -notmatch '^[a-f0-9]{64}$' -or $edits.pdf.outputs.docx) {
            throw 'The installed template edits returned unexpected output formats.'
        }
        $browser = Join-Path $installed 'dependencies/chromium/chrome-headless-shell.exe'
        $layout = Join-Path $repo 'tools/qualify_layout.py'
        $layoutArguments = @('-B', '-E', '-s', $layout, '--flow', 'viewport', "--node=$nodePath",
            "--browser=$browser", "--executable=$program")
        $layoutOutput = & $python @layoutArguments
        if ($LASTEXITCODE -ne 0) { throw "Installed browser viewport checks failed ($LASTEXITCODE)." }
        $viewport = $layoutOutput | Where-Object { $_.StartsWith('{') } | ConvertFrom-Json
        if ($viewport.flow -ne 'viewport' -or $viewport.cases -lt 1 -or $viewport.quick -ne $false -or
            $viewport.source_assets -ne $false -or $viewport.browser_zoom -ne $false -or
            $viewport.executable_sha256 -ne $manifest.executable_sha256) {
            throw 'The installed browser viewport receipt is incomplete.'
        }
        $viewport | Add-Member -NotePropertyName browser_sha256 -NotePropertyValue ((Get-FileHash -LiteralPath $browser -Algorithm SHA256).Hash.ToLowerInvariant())
        if ($reviewedExportTest) {
            $fixtureRoot = Join-Path $scratch 'reviewed-export'
            New-Item -ItemType Directory -Path $fixtureRoot | Out-Null
            $office = Join-Path $installed 'dependencies/libreoffice/program/soffice.com'
            $overrides = @{
                APPDATA = $fixtureRoot; TEMP = $fixtureRoot; TMP = $fixtureRoot
                WAYPOINT_SOFFICE = $office; WAYPOINT_PDF_PYTHON = $python
                PATH = $installed + [IO.Path]::PathSeparator + $env:PATH
            }
            $priorEnvironment = @{}
            $fixtureName = 'letter_export::tests::export_endpoint_records_original_draft_evidence_and_reviewed_edit'
            $log = Join-Path $fixtureRoot 'result.log'
            try {
                foreach ($name in $overrides.Keys) {
                    $priorEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
                    [Environment]::SetEnvironmentVariable($name, $overrides[$name], 'Process')
                }
                & $reviewedExportTest $fixtureName --exact --ignored --test-threads=1 2>&1 | Tee-Object -FilePath $log | Out-Host
                if ($LASTEXITCODE -ne 0) { throw "Reviewed export fixture failed ($LASTEXITCODE)." }
                $denominator = & $python -B -E -s -c "import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); from qualify_rehearsal import test_denominator; print(test_denominator(Path(sys.argv[2]).read_text(encoding='utf-8-sig'), 'rust', 1)['executed_tests'])" (Join-Path $repo 'tools') $log
                if ($LASTEXITCODE -ne 0 -or $denominator -ne '1') { throw 'Reviewed export fixture did not verify one test.' }
                $reviewedExport = @{
                    tests_passed = 1
                    test_executable_sha256 = (Get-FileHash -LiteralPath $reviewedExportTest -Algorithm SHA256).Hash.ToLowerInvariant()
                    office_sha256 = (Get-FileHash -LiteralPath $office -Algorithm SHA256).Hash.ToLowerInvariant()
                    pdf_python_sha256 = (Get-FileHash -LiteralPath $python -Algorithm SHA256).Hash.ToLowerInvariant()
                }
            } finally {
                foreach ($name in $priorEnvironment.Keys) {
                    if ($null -eq $priorEnvironment[$name]) {
                        Remove-Item -LiteralPath "Env:$name" -ErrorAction SilentlyContinue
                    } else {
                        [Environment]::SetEnvironmentVariable($name, $priorEnvironment[$name], 'Process')
                    }
                }
            }
        }
    }

    & $installer @installOptions -Uninstall
    if ((Test-Path -LiteralPath $installed) -or ($shortcut -and (Test-Path -LiteralPath $shortcut)) -or
        (Get-FileHash -LiteralPath $previousProgram -Algorithm SHA256).Hash -ne $priorProgramHash) {
        throw 'Uninstall did not remove the current program and preserve the previous copy.'
    }
    if ($priorCpuToolHashes) {
        $null = Get-VerifiedCpuToolHashes (Split-Path -Parent $previousProgram) $priorManifest
    }
    @{
        scope = if ($WithCpuTools) { 'CPU bundle, system PATH, fictional workspace' } else { 'Minimal bundle, system PATH, fictional workspace' }
        bundle_sha256 = $bundleHash
        administrator = $administrator
        default_install_and_shortcut = [bool]$shortcut
        pdf_tools_verified = $true
        repaired = -not $priorBundle
        interrupted_repair_recovery = $repairRecovery
        upgraded = [bool]$priorBundle
        previous_bundle_sha256 = $priorBundleHash
        previous_cpu_tool_sha256 = $priorCpuToolHashes
        uninstalled = $true
        restored = $restored
        viewport = $viewport
        reviewed_export = $reviewedExport
        offline_pdf_setup = $offline
    } | ConvertTo-Json -Depth 10 -Compress
} finally {
    $env:PATH = $previousPath
    Remove-Item -LiteralPath $scratch -Recurse -Force
}
