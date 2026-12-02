# Exercise the compiled program and bundled PDF tools in a disposable install.
param([switch]$WithCpuTools)

$ErrorActionPreference = 'Stop'
if ($env:OS -ne 'Windows_NT') { throw 'Installed workspace qualification requires Windows.' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../../..')).Path
$target = (Resolve-Path -LiteralPath (Join-Path $repo 'target')).Path
$nodePath = if ($WithCpuTools) {
    (Get-Command node.exe -CommandType Application -ErrorAction Stop | Select-Object -First 1).Source
}
$scratch = Join-Path $target ('installed-workspace-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $scratch | Out-Null
$bundle = Join-Path $scratch 'qualification.zip'
$extracted = Join-Path $scratch 'Extracted package'
$installed = Join-Path $scratch ('Smart Jobseeker ' + [char]0x00e9)
$program = Join-Path $installed 'SmartJobseeker.exe'
$installer = Join-Path $extracted 'install.ps1'
$backupQualifier = Join-Path $repo 'tools/qualify_workspace_backup.py'
$previousPath = $env:PATH

try {
    $packageArguments = @('-B', (Join-Path $PSScriptRoot 'package-windows.py'), '--release', '--output', $bundle, '--no-llama-cpp')
    if (-not $WithCpuTools) { $packageArguments += @('--no-chromium', '--no-libreoffice') }
    python @packageArguments
    if ($LASTEXITCODE -ne 0) { throw "Package assembly failed ($LASTEXITCODE)." }
    $bundleHash = (Get-FileHash -LiteralPath $bundle -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.Compression.ZipFile]::ExtractToDirectory($bundle, $extracted)
    $manifestPath = Join-Path $extracted 'app/package-manifest.json'
    $manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json

    & $installer -InstallDirectory $installed -NoShortcut
    if ((Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash -ne $manifest.executable_sha256) {
        throw 'The installed program differs from the package.'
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

    & $installer -InstallDirectory $installed -NoShortcut -Repair
    $previous = @(Get-ChildItem -LiteralPath $scratch -Filter '.smart-jobseeker-install-*' -Directory -Force)
    if ($previous.Count -ne 1) { throw 'One previous program directory should remain after repair.' }
    $previousProgram = Join-Path $previous[0].FullName 'previous/SmartJobseeker.exe'
    if ((Get-FileHash -LiteralPath $previousProgram -Algorithm SHA256).Hash -ne $manifest.executable_sha256) {
        throw 'The retained program differs from the original install.'
    }
    $recoveryArguments = @('-B', '-E', '-s', $backupQualifier, '--executable', $program, '--large-packet')
    if ($WithCpuTools) { $recoveryArguments += '--with-installed-cpu-tools' }
    $observation = & $python @recoveryArguments
    if ($LASTEXITCODE -ne 0) { throw "Installed workspace recovery failed ($LASTEXITCODE)." }
    $restored = $observation | ConvertFrom-Json
    if ($restored.binary_sha256 -ne $manifest.executable_sha256 -or $restored.database -ne 'SQLCipher and DPAPI') {
        throw 'The recovery result does not identify the packaged encrypted executable.'
    }
    $viewport = $null
    if ($WithCpuTools) {
        if (-not $restored.installed_cpu_tools.document.rendered -or -not $restored.installed_cpu_tools.browser_path_verified) {
            throw 'The recovery result is missing the installed CPU tools checks.'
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
    }

    & $installer -InstallDirectory $installed -NoShortcut -Uninstall
    if ((Test-Path -LiteralPath $installed) -or
        (Get-FileHash -LiteralPath $previousProgram -Algorithm SHA256).Hash -ne $manifest.executable_sha256) {
        throw 'Uninstall did not remove the current program and preserve the previous copy.'
    }
    $principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
    @{
        scope = if ($WithCpuTools) { 'CPU bundle, no shortcuts, system PATH, fictional workspace' } else { 'Minimal bundle, no shortcuts, system PATH, fictional workspace' }
        bundle_sha256 = $bundleHash
        administrator = $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
        pdf_tools_verified = $true
        repaired = $true
        uninstalled = $true
        restored = $restored
        viewport = $viewport
    } | ConvertTo-Json -Depth 10 -Compress
} finally {
    $env:PATH = $previousPath
    Remove-Item -LiteralPath $scratch -Recurse -Force
}
