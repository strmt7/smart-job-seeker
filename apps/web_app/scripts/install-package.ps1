param(
    [string]$InstallDirectory = (Join-Path $env:LOCALAPPDATA 'Programs/Smart Jobseeker'),
    [switch]$NoShortcut,
    [switch]$Repair,
    [string]$RestoreFrom,
    [string]$UpgradeFrom,
    [switch]$Uninstall
)
$ErrorActionPreference = 'Stop'
# Use the current PowerShell's built-ins even when a parent process supplied
# another edition's module search paths. This changes only this process.
foreach ($module in @('Microsoft.PowerShell.Management','Microsoft.PowerShell.Utility','Microsoft.PowerShell.Security')) {
    Import-Module -Name (Join-Path $PSHOME ('Modules/' + $module + '/' + $module + '.psd1')) -ErrorAction Stop
}
if ($env:OS -ne 'Windows_NT') { throw 'Smart Jobseeker installation requires Windows.' }
if ($InstallDirectory -notmatch '^(?:[A-Za-z]:[\\/]|\\\\[^\\/]+[\\/][^\\/]+)') { throw 'Choose an absolute installation path.' }
$fullPath = [IO.Path]::GetFullPath($InstallDirectory)
$InstallDirectory = $fullPath.TrimEnd([char[]]'\/')
if ($InstallDirectory -eq [IO.Path]::GetPathRoot($fullPath).TrimEnd([char[]]'\/')) {
    throw 'Select an installation directory below the drive or share root.'
}
$operationCount = [int][bool]$Repair + [int][bool]$RestoreFrom + [int][bool]$UpgradeFrom + [int][bool]$Uninstall
if ($operationCount -gt 1) { throw 'Choose one of repair, upgrade, restore or uninstall.' }
$replacing = $Repair -or [bool]$UpgradeFrom
if ($RestoreFrom -and $RestoreFrom -notmatch '^(?:[A-Za-z]:[\\/]|\\\\[^\\/]+[\\/][^\\/]+)') { throw 'Choose an absolute path to the recovery folder.' }
if ($UpgradeFrom -and $UpgradeFrom -notmatch '^(?:[A-Za-z]:[\\/]|\\\\[^\\/]+[\\/][^\\/]+)') { throw 'Choose the absolute path to the previous extracted package.' }
if ((Test-Path -LiteralPath $InstallDirectory) -and -not ($replacing -or $Uninstall)) {
    throw 'The installation directory already exists. Choose a new directory, repair with the original package, or upgrade from the previous package.'
}
if ($replacing -and -not (Test-Path -LiteralPath $InstallDirectory -PathType Container)) {
    throw 'Select an existing installation. Use -RestoreFrom to recover an interrupted replacement.'
}
$source = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot 'app'))
# Copying the package into its own tree can recursively copy the destination.
# Compare full path components rather than a raw prefix (app2 is not app).
$sourcePrefix = $source.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
if ($InstallDirectory.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an installation directory outside the extracted package app folder.'
}
$manifestPath = Join-Path $source 'package-manifest.json'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) { throw 'Package manifest is missing. Extract the complete package and try again.' }
# Resolve the existing source and destination ancestors through junctions and
# symlinks before comparing them. Never follow a link by deleting or moving it.
if (-not ('WaypointInstallerPathV2' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
using System.IO;
using System.Security.Cryptography;
using Microsoft.Win32.SafeHandles;
public static class WaypointInstallerPathV2 {
    public static string Sha256File(string path) {
        using (var hash = SHA256.Create())
        using (var file = File.OpenRead(path)) {
            return BitConverter.ToString(hash.ComputeHash(file)).Replace("-", "");
        }
    }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr security, uint creation, uint flags, IntPtr template);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern bool GetDiskFreeSpaceEx(string path, out ulong available, out ulong total, out ulong free);
    // Native directory APIs require an extended path on hosts without long-path opt-in.
    static string NativeDirectoryPath(string path) {
        string full = Path.GetFullPath(path);
        if (full.StartsWith(@"\\?\", StringComparison.Ordinal) ||
            full.StartsWith(@"\\.\", StringComparison.Ordinal)) return full;
        if (full.StartsWith(@"\\", StringComparison.Ordinal)) return @"\\?\UNC\" + full.Substring(2);
        return @"\\?\" + full;
    }
    public static ulong AvailableBytes(string path) {
        ulong available, total, free;
        if (!GetDiskFreeSpaceEx(NativeDirectoryPath(path), out available, out total, out free)) throw new Win32Exception(Marshal.GetLastWin32Error());
        return available;
    }
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern uint GetFinalPathNameByHandle(SafeFileHandle handle, StringBuilder path, uint size, uint flags);
    public static string ResolveDirectory(string path) {
        using (var handle = CreateFile(NativeDirectoryPath(path), 0, 7, IntPtr.Zero, 3, 0x02000000, IntPtr.Zero)) {
            if (handle.IsInvalid) throw new Win32Exception(Marshal.GetLastWin32Error());
            var value = new StringBuilder(32768);
            uint length = GetFinalPathNameByHandle(handle, value, (uint)value.Capacity, 0);
            if (length == 0) throw new Win32Exception(Marshal.GetLastWin32Error());
            if (length >= value.Capacity) throw new InvalidOperationException("Resolved path is too long.");
            string result = value.ToString();
            if (result.StartsWith(@"\\?\UNC\", StringComparison.OrdinalIgnoreCase)) return @"\\" + result.Substring(8);
            if (result.StartsWith(@"\\?\", StringComparison.OrdinalIgnoreCase)) return result.Substring(4);
            return result;
        }
    }
}
"@
}
function Resolve-ProspectiveDirectory([string]$Path) {
    <#
    .SYNOPSIS
    Resolve an existing installation ancestor and the proposed remaining directory components.
    .PARAMETER Path
    Proposed installation directory path.
    .OUTPUTS
    Absolute resolved prospective directory; throws if an ancestor cannot be verified.
    #>
    $current = $Path
    $missing = @()
    while (-not (Test-Path -LiteralPath $current -PathType Container)) {
        if (Test-Path -LiteralPath $current) { throw 'An installation parent exists but is not a directory.' }
        $parent = [IO.Path]::GetDirectoryName($current)
        if (-not $parent -or $parent -eq $current) { throw 'Could not resolve an existing installation parent.' }
        $missing = @([IO.Path]::GetFileName($current)) + $missing
        $current = $parent
    }
    $resolved = [WaypointInstallerPathV2]::ResolveDirectory($current)
    foreach ($component in $missing) { $resolved = Join-Path $resolved $component }
    return [IO.Path]::GetFullPath($resolved)
}
try {
    $resolvedSource = [WaypointInstallerPathV2]::ResolveDirectory($source)
    $resolvedDestination = Resolve-ProspectiveDirectory $InstallDirectory
} catch { throw "Could not verify the installation path; nothing was copied. $($_.Exception.Message)" }
$resolvedPrefix = $resolvedSource.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
$destinationPrefix = $resolvedDestination.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
if ($resolvedDestination.Equals($resolvedSource, [StringComparison]::OrdinalIgnoreCase) -or
    $resolvedDestination.StartsWith($resolvedPrefix, [StringComparison]::OrdinalIgnoreCase) -or
    $resolvedSource.StartsWith($destinationPrefix, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Choose an installation directory outside the extracted package app folder.'
}
if (($replacing -or $Uninstall) -and (Test-Path -LiteralPath $InstallDirectory) -and
    ((Get-Item -LiteralPath $InstallDirectory -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Select the installation directory itself.'
}
$InstallDirectory = $resolvedDestination
$source = $resolvedSource
$sourcePrefix = $resolvedPrefix
$manifestPath = Join-Path $source 'package-manifest.json'
function Read-InstallerManifest([string]$Path) {
    <#
    .SYNOPSIS
    Read and validate the saved installer package identity manifest.
    .PARAMETER Path
    Manifest file path.
    .OUTPUTS
    Validated package metadata; throws on invalid identity.
    #>
    try { $metadata = [IO.File]::ReadAllText($Path, [Text.Encoding]::UTF8) | ConvertFrom-Json } catch {
        throw 'Package manifest is missing or invalid. Extract the complete package and try again.'
    }
    if ($metadata.openssl_dll -notmatch '^libcrypto[A-Za-z0-9_.-]*\.dll$' -or
        $metadata.openssl_sha256 -notmatch '^[a-fA-F0-9]{64}$' -or
        $metadata.executable_sha256 -notmatch '^[a-fA-F0-9]{64}$') {
        throw 'Package manifest does not contain valid runtime information.'
    }
    return $metadata
}
function Assert-InstallerApplication([string]$Directory, $Manifest) {
    <#
    .SYNOPSIS
    Verify the required program and bundled dependency files against the selected package manifest.
    .PARAMETER Directory
    Existing package or installed program directory.
    .PARAMETER Manifest
    Parsed expected package metadata.
    .OUTPUTS
    None. Throws when required files or their identities differ.
    #>
    foreach ($entry in @(
        @{ Name = 'SmartJobseeker.exe'; Hash = $Manifest.executable_sha256 },
        @{ Name = $Manifest.openssl_dll; Hash = $Manifest.openssl_sha256 }
    )) {
        $file = Join-Path $Directory $entry.Name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or
            [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Hash) {
            throw "Application file $($entry.Name) is missing or does not match its manifest: $Directory"
        }
    }
}
$manifestHash = [WaypointInstallerPathV2]::Sha256File($manifestPath)
$manifest = Read-InstallerManifest $manifestPath
Assert-InstallerApplication $source $manifest
$vcrtFiles = @()
if ($null -ne $manifest.vcrt_files) { $vcrtFiles = @($manifest.vcrt_files.PSObject.Properties) }
if ($vcrtFiles.Count -gt 0) {
    if ($vcrtFiles.Count -ne 12 -or -not $manifest.vcrt_files.'msvcp140.dll' -or -not $manifest.vcrt_files.'vcruntime140.dll') { throw 'Microsoft runtime inventory is incomplete.' }
    $seenVcrt = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($entry in $vcrtFiles) {
        if ($entry.Name -notmatch '^(?:vcruntime|msvcp|concrt|vccorlib|vcamp|vcomp)140(?:_[a-z0-9_]+)?\.dll$' -or $entry.Value -notmatch '^[a-fA-F0-9]{64}$' -or -not $seenVcrt.Add($entry.Name)) { throw 'Microsoft runtime inventory contains an invalid entry.' }
        $file = Join-Path $source $entry.Name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Value) { throw "Microsoft runtime file is missing or damaged: $($entry.Name)." }
    }
}
$pythonFiles = @($manifest.python_files.PSObject.Properties)
if ($pythonFiles.Count -lt 1 -or $pythonFiles.Count -gt 10000 -or -not $manifest.python_files.'dependencies/python/python.exe') {
    throw 'Package manifest is missing the bundled Python runtime inventory.'
}
foreach ($entry in $pythonFiles) {
    $name = $entry.Name
    if ($name -notmatch '^dependencies/python/[A-Za-z0-9_.+/-]+$' -or $name -match '(^|/)\.\.?(?:/|$)' -or $entry.Value -notmatch '^[a-fA-F0-9]{64}$') {
        throw 'Package manifest contains an invalid Python runtime entry.'
    }
    $file = Join-Path $source $name
    if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Value) {
        throw "Bundled Python file is missing or damaged: $name. Extract the complete package and try again."
    }
}
$officeFiles = @()
if ($null -ne $manifest.libreoffice_files) {
    $officeFiles = @($manifest.libreoffice_files.PSObject.Properties)
}
if ($officeFiles.Count -gt 0) {
    $officeLicense = @('dependencies/libreoffice/LICENSE', 'dependencies/libreoffice/LICENSE.txt', 'dependencies/libreoffice/LICENSE.html') | Where-Object { $manifest.libreoffice_files.$_ }
    if ($officeFiles.Count -gt 50000 -or -not $manifest.libreoffice_files.'dependencies/libreoffice/program/soffice.com' -or -not $officeLicense) {
        throw 'Package manifest contains an incomplete LibreOffice runtime inventory.'
    }
    foreach ($entry in $officeFiles) {
        $name = $entry.Name
        if (-not $name.StartsWith('dependencies/libreoffice/', [StringComparison]::Ordinal) -or $name -match '[\\:*?"<>|\x00-\x1f]' -or $name -match '(^|/)\.{1,2}(/|$)|//|[. ](/|$)' -or $entry.Value -notmatch '^[a-fA-F0-9]{64}$') {
            throw 'Package manifest contains an invalid LibreOffice runtime entry.'
        }
        $file = Join-Path $source $name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Value) {
            throw "Bundled LibreOffice file is missing or damaged: $name. Extract the complete package and try again."
        }
    }
}
$llamaFiles = @()
if ($null -ne $manifest.llama_cpp_files) { $llamaFiles = @($manifest.llama_cpp_files.PSObject.Properties) }
$llamaRoot = Join-Path $source 'dependencies/llama-cpp'
if ($llamaFiles.Count -eq 0 -and (Test-Path -LiteralPath $llamaRoot)) {
    throw 'The package contains an unlisted llama.cpp runtime.'
}
if ($llamaFiles.Count -gt 0) {
    $requiredLlama = @('llama-server.exe', 'llama-server-impl.dll', 'ggml-vulkan.dll', 'mtmd.dll', 'LICENSE', 'LICENSE-LLVM-OpenMP')
    if ($llamaFiles.Count -gt 64 -or @($requiredLlama | Where-Object { -not $manifest.llama_cpp_files."dependencies/llama-cpp/$_" }).Count -gt 0) {
        throw 'Package manifest contains an incomplete llama.cpp runtime inventory.'
    }
    $rootItem = Get-Item -LiteralPath $llamaRoot -Force -ErrorAction Stop
    if (-not $rootItem.PSIsContainer -or ($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
        throw 'The bundled llama.cpp runtime must be a regular directory.'
    }
    $expectedLlama = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($entry in $llamaFiles) {
        if ($entry.Name -cnotmatch '^dependencies/llama-cpp/(?:LICENSE(?:-LLVM-OpenMP)?|[a-z0-9_-]+\.(?:exe|dll))$' -or $entry.Value -notmatch '^[a-fA-F0-9]{64}$') {
            throw 'Package manifest contains an invalid llama.cpp runtime entry.'
        }
        if (-not $expectedLlama.Add($entry.Name)) { throw 'Package manifest contains duplicate llama.cpp runtime entries.' }
    }
    foreach ($item in @(Get-ChildItem -LiteralPath $llamaRoot -Force -ErrorAction Stop)) {
        $name = 'dependencies/llama-cpp/' + $item.Name
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 -or -not $expectedLlama.Remove($name)) {
            throw 'The bundled llama.cpp runtime contains an unexpected file or link.'
        }
        if ([WaypointInstallerPathV2]::Sha256File($item.FullName) -ne $manifest.llama_cpp_files.$name) {
            throw "Bundled llama.cpp file is damaged: $name. Extract the complete package and try again."
        }
    }
    if ($expectedLlama.Count -ne 0) { throw 'The bundled llama.cpp inventory is missing files.' }
}
$chromiumFiles = @()
if ($null -ne $manifest.chromium_files) { $chromiumFiles = @($manifest.chromium_files.PSObject.Properties) }
$chromiumRoot = Join-Path $source 'dependencies/chromium'
if ($chromiumFiles.Count -eq 0 -and (Test-Path -LiteralPath $chromiumRoot)) {
    throw 'The package contains an unlisted Chromium runtime.'
}
if ($chromiumFiles.Count -gt 0) {
    $expectedChromium = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $fullBrowser = $manifest.chromium_files.'dependencies/chromium/chrome.exe' -and $manifest.chromium_files.'dependencies/chromium/LICENSES.chromium.html'
    $headlessBrowser = $manifest.chromium_files.'dependencies/chromium/chrome-headless-shell.exe' -and $manifest.chromium_files.'dependencies/chromium/LICENSE.headless_shell' -and $manifest.chromium_files.'dependencies/chromium/icudtl.dat'
    if ($chromiumFiles.Count -gt 50000 -or -not ($fullBrowser -or $headlessBrowser)) {
        throw 'Package manifest contains an incomplete Chromium runtime inventory.'
    }
    foreach ($entry in $chromiumFiles) {
        $name = $entry.Name
        if (-not $name.StartsWith('dependencies/chromium/', [StringComparison]::Ordinal) -or $name -match '[\\:*?"<>|\x00-\x1f]' -or $name -match '(^|/)\.{1,2}(/|$)|//|[. ](/|$)' -or $entry.Value -notmatch '^[a-fA-F0-9]{64}$') {
            throw 'Package manifest contains an invalid Chromium runtime entry.'
        }
        if (-not $expectedChromium.Add($name)) { throw 'Package manifest contains duplicate Chromium runtime entries.' }
        $file = Join-Path $source $name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Value) {
            throw "Bundled Chromium file is missing or damaged: $name. Extract the complete package and try again."
        }
    }
    $rootItem = Get-Item -LiteralPath $chromiumRoot -Force -ErrorAction Stop
    if (($rootItem.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'The bundled Chromium directory cannot be a link.' }
    foreach ($item in @(Get-ChildItem -LiteralPath $chromiumRoot -Force -Recurse -ErrorAction Stop)) {
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { throw 'The bundled Chromium runtime cannot contain links.' }
        if (-not $item.PSIsContainer) {
            if (-not $item.FullName.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase)) { throw 'The bundled Chromium runtime escaped the package directory.' }
            $relative = $item.FullName.Substring($sourcePrefix.Length).Replace('\', '/')
            if (-not $expectedChromium.Remove($relative)) { throw 'The bundled Chromium runtime contains an unlisted file.' }
        }
    }
    if ($expectedChromium.Count -ne 0) { throw 'The bundled Chromium inventory was not fully verified.' }
}
function Assert-InstallerDirectory([string]$Directory) {
    <#
    .SYNOPSIS
    Require an existing ordinary program directory under the installer path policy.
    .PARAMETER Directory
    Directory to verify.
    .OUTPUTS
    None. Throws if the directory cannot be admitted.
    #>
    $item = Get-Item -LiteralPath $Directory -Force -ErrorAction Stop
    if (-not $item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        -not [WaypointInstallerPathV2]::ResolveDirectory($Directory).Equals($Directory, [StringComparison]::OrdinalIgnoreCase)) {
        throw "The installation directory changed or contains a link: $Directory"
    }
}

function Test-InstallerPythonCache([string]$Path, [string]$Relative, $Expected) {
    <#
    .SYNOPSIS
    Check whether a runtime-generated Python cache belongs to the verified package inventory.
    .PARAMETER Path
    Observed cache directory.
    .PARAMETER Relative
    Package-relative cache path.
    .PARAMETER Expected
    Expected package tree mapping.
    .OUTPUTS
    Boolean indicating whether the observed cache is eligible for retention.
    #>
    $parent = [IO.Path]::GetDirectoryName($Relative)
    if ([string]::IsNullOrEmpty($parent) -or [IO.Path]::GetFileName($Relative) -ne '__pycache__' -or
        -not $Expected.ContainsKey($parent) -or -not $Expected[$parent]) {
        return $false
    }
    $separator = [IO.Path]::DirectorySeparatorChar
    $python = [IO.Path]::Combine('dependencies', 'python')
    $library = [IO.Path]::Combine($python, 'Lib')
    $office = [IO.Path]::Combine('dependencies', 'libreoffice')
    if ($parent.StartsWith(($office + $separator), [StringComparison]::OrdinalIgnoreCase)) {
        # LibreOffice also imports modules from its bundled extensions.
        $python = [IO.Path]::Combine($office, 'program')
    } elseif ($parent -ne $library -and -not $parent.StartsWith(($library + $separator), [StringComparison]::OrdinalIgnoreCase)) {
        return $false
    }
    $entries = [IO.Directory]::EnumerateFileSystemEntries($Path).GetEnumerator()
    try {
        while ($entries.MoveNext()) {
            $entry = $entries.Current
            if ([IO.File]::GetAttributes($entry) -band ([IO.FileAttributes]::Directory -bor [IO.FileAttributes]::ReparsePoint)) {
                return $false
            }
            $name = [IO.Path]::GetFileName($entry)
            $match = [regex]::Match($name, '^(?<module>.+)\.cpython-(?<version>[0-9]{2,5}t?)(?:\.opt-[12])?\.pyc$', [Text.RegularExpressions.RegexOptions]::IgnoreCase)
            if (-not $match.Success) { return $false }
            $source = [IO.Path]::Combine($parent, ($match.Groups['module'].Value + '.py'))
            $runtime = [IO.Path]::Combine($python, ('python' + $match.Groups['version'].Value + '.dll'))
            if (-not $Expected.ContainsKey($source) -or $Expected[$source] -or
                -not $Expected.ContainsKey($runtime) -or $Expected[$runtime]) { return $false }
        }
    } finally {
        $entries.Dispose()
    }
    return $true
}

function Get-InstallerDirectoryPrefix([string]$Directory, [int]$Limit) {
    <#
    .SYNOPSIS
    Read at most the requested number of immediate directory entries and dispose the enumerator.
    .PARAMETER Directory
    Existing directory.
    .PARAMETER Limit
    Maximum entries to return.
    .OUTPUTS
    The bounded sequence of immediate entry paths.
    #>
    $entries = [IO.Directory]::EnumerateFileSystemEntries($Directory).GetEnumerator()
    try {
        for ($index = 0; $index -lt $Limit -and $entries.MoveNext(); $index++) {
            $entries.Current
        }
    } finally {
        $entries.Dispose()
    }
}

function Test-InstallerRuntimeCache([string]$Path, [string]$Relative, $Expected) {
    <#
    .SYNOPSIS
    Check an observed generated runtime cache against the matching package policy.
    .PARAMETER Path
    Observed cache directory.
    .PARAMETER Relative
    Package-relative path.
    .PARAMETER Expected
    Expected package tree mapping.
    .OUTPUTS
    Boolean indicating whether the runtime cache can be treated separately from program files.
    #>
    $office = [IO.Path]::Combine('dependencies', 'libreoffice')
    if ($Relative -ne [IO.Path]::Combine($office, 'share', 'uno_packages')) {
        return (Test-InstallerPythonCache $Path $Relative $Expected)
    }
    $bootstrap = [IO.Path]::Combine($office, 'program', 'louno.ini')
    if (-not $Expected.ContainsKey($bootstrap) -or $Expected[$bootstrap]) { return $false }
    # The old conversion worker made an empty shared deployment cache.
    $directory = $Path
    foreach ($name in @('cache', 'uno_packages')) {
        $entries = @(Get-InstallerDirectoryPrefix $directory 2)
        if ($entries.Count -eq 0) { return $true }
        if ($entries.Count -ne 1 -or [IO.Path]::GetFileName($entries[0]) -ne $name) { return $false }
        $directory = $entries[0]
        $attributes = [IO.File]::GetAttributes($directory)
        if (-not ($attributes -band [IO.FileAttributes]::Directory) -or
            ($attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
    }
    return (@(Get-InstallerDirectoryPrefix $directory 1).Count -eq 0)
}

function Get-InstallerTree([string]$Directory, $Expected, [Collections.Generic.List[string]]$RuntimeCaches) {
    <#
    .SYNOPSIS
    Inventory the ordinary installed program files and directories, retaining eligible generated cache references separately.
    .PARAMETER Directory
    Program directory to inspect.
    .PARAMETER Expected
    Optional expected package tree.
    .PARAMETER RuntimeCaches
    Optional collection receiving recognized runtime cache paths.
    .OUTPUTS
    Case-insensitive mapping of relative paths to directory flags; throws on unverified entries.
    #>
    Assert-InstallerDirectory $Directory
    $prefix = $Directory.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
    $paths = [Collections.Generic.Dictionary[string,bool]]::new([StringComparer]::OrdinalIgnoreCase)
    $pending = [Collections.Generic.Stack[string]]::new()
    $pending.Push($Directory)
    while ($pending.Count) {
        $entries = [IO.Directory]::EnumerateFileSystemEntries($pending.Pop()).GetEnumerator()
        try {
            while ($entries.MoveNext()) {
                $path = $entries.Current
                $attributes = [IO.File]::GetAttributes($path)
                if (($attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
                    throw "Installation trees cannot contain links: $path"
                }
                $isDirectory = ($attributes -band [IO.FileAttributes]::Directory) -ne 0
                $relative = $path.Substring($prefix.Length)
                if ($null -ne $Expected -and (-not $Expected.ContainsKey($relative) -or $Expected[$relative] -ne $isDirectory)) {
                    if ($null -ne $RuntimeCaches -and $isDirectory -and -not $Expected.ContainsKey($relative) -and
                        (Test-InstallerRuntimeCache $path $relative $Expected)) {
                        $RuntimeCaches.Add($relative)
                        continue
                    }
                    throw "A file or folder is outside this package inventory: $relative"
                }
                $paths.Add($relative, $isDirectory)
                if ($isDirectory) { $pending.Push($path) }
            }
        } finally {
            $entries.Dispose()
        }
    }
    return ,$paths
}

function Assert-OriginalPackageManifest([string]$Directory, [string]$PackageHash) {
    <#
    .SYNOPSIS
    Verify the retained original installer manifest against its exact package fingerprint.
    .PARAMETER Directory
    Existing original or retained program directory.
    .PARAMETER PackageHash
    Expected manifest SHA-256.
    .OUTPUTS
    None. Throws if the original manifest is missing or changed.
    #>
    Assert-InstallerDirectory $Directory
    $path = Join-Path $Directory 'package-manifest.json'
    $identityFile = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
    if (-not $identityFile -or $identityFile.PSIsContainer -or ($identityFile.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        [WaypointInstallerPathV2]::Sha256File($path) -ne $PackageHash) {
        throw 'Choose the original package for this installation.'
    }
}

function Assert-OriginalFiles([string]$Directory, [string]$OriginalDirectory, $Actual) {
    <#
    .SYNOPSIS
    Verify observed program members against their retained original files.
    .PARAMETER Directory
    Current program or removal directory.
    .PARAMETER OriginalDirectory
    Retained verified original program directory.
    .PARAMETER Actual
    Observed program tree inventory.
    .OUTPUTS
    None. Throws if any observed original file differs.
    #>
    foreach ($entry in $Actual.GetEnumerator()) {
        if ($entry.Value) { continue }
        $installed = Join-Path $Directory $entry.Key
        $original = Join-Path $OriginalDirectory $entry.Key
        if ([WaypointInstallerPathV2]::Sha256File($installed) -ne [WaypointInstallerPathV2]::Sha256File($original)) {
            throw "A program file differs from its original package: $($entry.Key)."
        }
    }
}

function Assert-OriginalPackage([string]$Directory, $PackageTree, [string]$PackageHash, [string]$OriginalDirectory, [Collections.Generic.List[string]]$RuntimeCaches) {
    <#
    .SYNOPSIS
    Verify the installed original package and capture its eligible generated runtime cache references.
    .PARAMETER Directory
    Existing installed program directory.
    .PARAMETER PackageTree
    Expected package tree.
    .PARAMETER PackageHash
    Expected manifest SHA-256.
    .PARAMETER OriginalDirectory
    Optional retained original program directory.
    .PARAMETER RuntimeCaches
    Collection receiving eligible generated cache paths.
    .OUTPUTS
    None. Throws when the original package cannot be verified.
    #>
    Assert-OriginalPackageManifest $Directory $PackageHash
    $actual = Get-InstallerTree $Directory $PackageTree $RuntimeCaches
    if ($OriginalDirectory) {
        if ($actual.Count -ne $PackageTree.Count) {
            throw 'The previous installation is incomplete. Repair it with its original package before upgrading.'
        }
        Assert-OriginalFiles $Directory $OriginalDirectory $actual
    }
}

function Get-InstallerKey([string]$Directory) {
    <#
    .SYNOPSIS
    Derive the stable installer ownership key from the resolved directory identity.
    .PARAMETER Directory
    Resolved installation directory.
    .OUTPUTS
    SHA-256 hex key.
    #>
    $hasher = [Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes($Directory.ToUpperInvariant())
        return [BitConverter]::ToString($hasher.ComputeHash($bytes)).Replace('-', '')
    } finally { $hasher.Dispose() }
}

function Enter-InstallerLock([string]$Directory) {
    <#
    .SYNOPSIS
    Acquire the exclusive installer lease for the resolved program directory.
    .PARAMETER Directory
    Resolved installation directory.
    .OUTPUTS
    Owned mutex lease; caller releases and disposes it.
    #>
    $key = Get-InstallerKey $Directory
    $lease = [Threading.Mutex]::new($false, ('Global\SmartJobseeker-Install-' + $key))
    try {
        if (-not $lease.WaitOne(0)) { throw 'An installer is already changing this program directory.' }
    } catch [Threading.AbandonedMutexException] {
        # Ownership transfers on abandonment. The caller rechecks disk state.
    } catch {
        $lease.Dispose()
        throw
    }
    return $lease
}

function Move-InstallerDirectory([string]$Directory, [string]$Destination) {
    <#
    .SYNOPSIS
    Move the owned program directory to its admitted destination using bounded retries.
    .PARAMETER Directory
    Existing owned program directory.
    .PARAMETER Destination
    New admitted destination path.
    .OUTPUTS
    None. Throws when the directory move cannot complete.
    #>
    $parent = [IO.Path]::GetDirectoryName($Destination)
    $delays = @(100, 200, 400, 800)
    # Windows access denied, sharing violation and lock violation HRESULTs.
    $retryable = @(0x80070005, 0x80070020, 0x80070021)
    for ($attempt = 0; $attempt -le $delays.Count; $attempt++) {
        Assert-InstallerDirectory $Directory
        Assert-InstallerDirectory $parent
        try {
            [IO.Directory]::Move($Directory, $Destination)
            return
        } catch {
            if ($attempt -eq $delays.Count -or $_.Exception.GetBaseException().HResult -notin $retryable -or
                (Test-Path -LiteralPath $Destination)) {
                throw
            }
        }
        Start-Sleep -Milliseconds $delays[$attempt]
    }
}

function Preserve-InstallerRuntimeCaches([string]$Directory, $PackageTree, [Collections.Generic.List[string]]$Caches, [string]$Destination) {
    <#
    .SYNOPSIS
    Retain only the recognized generated runtime cache directories before moving a verified program.
    .PARAMETER Directory
    Existing program directory.
    .PARAMETER PackageTree
    Expected package tree mapping.
    .PARAMETER Caches
    Recognized generated cache relative paths.
    .PARAMETER Destination
    New cache retention directory.
    .OUTPUTS
    None. Retains the recognized caches or throws if their identities changed.
    #>
    if ($Caches.Count -eq 0) { return }
    Assert-InstallerDirectory ([IO.Path]::GetDirectoryName($Destination))
    if (Test-Path -LiteralPath $Destination) { throw "The cache retention path already exists: $Destination" }
    [IO.Directory]::CreateDirectory($Destination) | Out-Null
    Assert-InstallerDirectory $Destination
    Write-Host "Preserving older runtime caches in $Destination."
    foreach ($relative in $Caches) {
        $cache = Join-Path $Directory $relative
        $retained = Join-Path $Destination $relative
        Assert-InstallerDirectory $cache
        if (-not (Test-InstallerRuntimeCache $cache $relative $PackageTree)) {
            throw "An older runtime cache changed during installation: $relative"
        }
        $parent = [IO.Path]::GetDirectoryName($retained)
        if (-not (Resolve-ProspectiveDirectory $parent).Equals($parent, [StringComparison]::OrdinalIgnoreCase)) {
            throw "The cache retention path changed: $parent"
        }
        [IO.Directory]::CreateDirectory($parent) | Out-Null
        Move-InstallerDirectory $cache $retained
    }
}

function Assert-InstallerIdle([string]$Directory) {
    <#
    .SYNOPSIS
    Require the exact installed application process to be stopped before changing its program files.
    .PARAMETER Directory
    Resolved installed program directory.
    .OUTPUTS
    None. Throws while the exact installed application is active.
    #>
    $executable = Join-Path $Directory 'SmartJobseeker.exe'
    if (Get-Process -Name SmartJobseeker -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $executable }) {
        throw 'Exit Smart Jobseeker before changing this installation.'
    }
}

function Get-InstallerRemovalDirectory([string]$Directory) {
    <#
    .SYNOPSIS
    Derive the deterministic owned removal directory for the resolved installation.
    .PARAMETER Directory
    Resolved installed program directory.
    .OUTPUTS
    Owned sibling removal directory path.
    #>
    $key = (Get-InstallerKey $Directory).Substring(0, 32)
    return Join-Path ([IO.Path]::GetDirectoryName($Directory)) ('.smart-jobseeker-remove-' + $key)
}

function Remove-InstalledProgram([string]$Directory, [string]$RemovalDirectory, [string]$OriginalDirectory, $OriginalTree, [string]$OriginalHash) {
    <#
    .SYNOPSIS
    Remove only the verified original installed program or resume its matching interrupted removal.
    .PARAMETER Directory
    Resolved installed program directory.
    .PARAMETER RemovalDirectory
    Matching owned removal directory.
    .PARAMETER OriginalDirectory
    Retained original program reference.
    .PARAMETER OriginalTree
    Verified original program tree.
    .PARAMETER OriginalHash
    Expected original manifest fingerprint.
    .OUTPUTS
    None. Preserves conflicting or unverified content and throws when removal cannot be verified.
    #>
    $installed = Test-Path -LiteralPath $Directory
    if ($installed -and (Test-Path -LiteralPath $RemovalDirectory)) {
        throw 'An interrupted removal and a current installation both exist. The two program folders were preserved.'
    }
    $workingDirectory = if ($installed) { $Directory } else { $RemovalDirectory }
    if (-not (Test-Path -LiteralPath $workingDirectory)) { return }
    $runtimeCaches = $null
    if ($installed) {
        Assert-OriginalPackageManifest $workingDirectory $OriginalHash
        Assert-InstallerIdle $Directory
        $runtimeCaches = [Collections.Generic.List[string]]::new()
    }
    $actual = Get-InstallerTree $workingDirectory $OriginalTree $runtimeCaches
    if (-not $installed -and $actual.Count -gt 0) {
        Assert-OriginalPackageManifest $workingDirectory $OriginalHash
    }
    Assert-OriginalFiles $workingDirectory $OriginalDirectory $actual
    if ($installed) {
        $retained = Join-Path ([IO.Path]::GetDirectoryName($Directory)) ('.smart-jobseeker-python-cache-' + [guid]::NewGuid().ToString('N'))
        Preserve-InstallerRuntimeCaches $Directory $OriginalTree $runtimeCaches $retained
        Move-InstallerDirectory $Directory $RemovalDirectory
    }

    # Keep the package identity until the other entries have been removed. A
    # later invocation can verify and finish a partially emptied directory.
    foreach ($entry in ($actual.GetEnumerator() | Sort-Object { $_.Key.Length } -Descending)) {
        if ($entry.Key -eq 'package-manifest.json') { continue }
        $file = Join-Path $RemovalDirectory $entry.Key
        if ($entry.Value) {
            Assert-InstallerDirectory $file
            [IO.Directory]::Delete($file, $false)
        } else {
            Assert-InstallerDirectory ([IO.Path]::GetDirectoryName($file))
            if ([IO.File]::GetAttributes($file) -band ([IO.FileAttributes]::ReparsePoint -bor [IO.FileAttributes]::Directory)) {
                throw "A program file changed during removal: $($entry.Key)"
            }
            [IO.File]::Delete($file)
        }
    }
    Assert-InstallerDirectory $RemovalDirectory
    $identity = Join-Path $RemovalDirectory 'package-manifest.json'
    $remaining = @([IO.Directory]::EnumerateFileSystemEntries($RemovalDirectory))
    if ($remaining.Count -gt 0) {
        if ($remaining.Count -ne 1 -or $remaining[0] -ne $identity -or
            ([IO.File]::GetAttributes($identity) -band ([IO.FileAttributes]::ReparsePoint -bor [IO.FileAttributes]::Directory)) -or
            [WaypointInstallerPathV2]::Sha256File($identity) -ne $OriginalHash) {
            throw "Unexpected content remains in the program removal folder: $RemovalDirectory"
        }
        [IO.File]::Delete($identity)
    }
    [IO.Directory]::Delete($RemovalDirectory, $false)
}

function Get-WaypointShortcutPath([string]$ProgramsDirectory) {
    <#
    .SYNOPSIS
    Resolve the program shortcut path within the selected Programs directory.
    .PARAMETER ProgramsDirectory
    Existing selected Programs directory.
    .OUTPUTS
    Owned shortcut path; throws if the directory is invalid.
    #>
    if (-not $ProgramsDirectory -or -not [IO.Path]::IsPathRooted($ProgramsDirectory) -or
        -not (Test-Path -LiteralPath $ProgramsDirectory -PathType Container)) {
        throw 'The current user Start Menu Programs folder is unavailable. Use -NoShortcut to leave shortcuts alone.'
    }
    return Join-Path $ProgramsDirectory 'Smart Jobseeker.lnk'
}

function Remove-InstallerShortcut([string]$Directory, [string]$ProgramsDirectory) {
    <#
    .SYNOPSIS
    Remove only a shortcut whose target, working directory and ownership description match the installation.
    .PARAMETER Directory
    Resolved installed program directory.
    .PARAMETER ProgramsDirectory
    Selected Programs directory.
    .OUTPUTS
    None. Leaves absent or nonmatching shortcuts untouched.
    #>
    $shortcut = Get-WaypointShortcutPath $ProgramsDirectory
    if (-not (Test-Path -LiteralPath $shortcut -PathType Leaf)) { return }
    if ((Get-Item -LiteralPath $shortcut -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) { return }
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($shortcut)
    if ($link.Description -eq $shortcutDescription -and
        [string]::Equals($link.TargetPath, (Join-Path $Directory 'SmartJobseeker.exe'), [StringComparison]::OrdinalIgnoreCase) -and
        [string]::Equals($link.WorkingDirectory, $Directory, [StringComparison]::OrdinalIgnoreCase)) {
        [IO.File]::Delete($shortcut)
    }
}

$shortcutDescription = 'Smart Jobseeker local workspace'
$packageTree = Get-InstallerTree $source
# The previous package has its own verified tree and is retained for rollback.
$dependencyRoots = @('python', 'libreoffice', 'llama-cpp', 'chromium')
foreach ($component in @(Get-ChildItem -LiteralPath (Join-Path $source 'dependencies') -Force -ErrorAction Stop)) {
    if (-not $component.PSIsContainer -or $component.Name -notin $dependencyRoots) {
        throw "The package contains an unlisted dependency component: $($component.Name). Extract the complete current package."
    }
}
$destinationParent = [IO.Path]::GetDirectoryName($InstallDirectory)
$removalDirectory = Get-InstallerRemovalDirectory $InstallDirectory
if ($Uninstall) {
    if ($source.Equals($removalDirectory, [StringComparison]::OrdinalIgnoreCase) -or
        $source.StartsWith(($removalDirectory + [IO.Path]::DirectorySeparatorChar), [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Extract the original package outside the program removal folder.'
    }
    $lease = Enter-InstallerLock $InstallDirectory
    try {
        try {
            Remove-InstalledProgram $InstallDirectory $removalDirectory $source $packageTree $manifestHash
        } catch {
            if ((Test-Path -LiteralPath $removalDirectory) -and -not (Test-Path -LiteralPath $InstallDirectory)) {
                throw "Removal paused at $removalDirectory. Retry -Uninstall with the original package. $($_.Exception.Message)"
            }
            throw
        }
        if (-not $NoShortcut) {
            try {
                Remove-InstallerShortcut $InstallDirectory ([Environment]::GetFolderPath([Environment+SpecialFolder]::Programs))
            } catch { Write-Warning "Program files were removed. Start Menu cleanup was incomplete. $($_.Exception.Message)" }
        }
    } finally {
        $lease.ReleaseMutex()
        $lease.Dispose()
    }
    Write-Host 'Smart Jobseeker program files are removed. Workspace data and recovery copies are preserved.'
    return
}
if ($RestoreFrom) {
    $restoreRoot = [IO.Path]::GetFullPath($RestoreFrom).TrimEnd([char[]]'\/')
    if (-not [string]::Equals([IO.Path]::GetDirectoryName($restoreRoot), $destinationParent, [StringComparison]::OrdinalIgnoreCase) -or
        [IO.Path]::GetFileName($restoreRoot) -notmatch '^\.smart-jobseeker-install-[a-f0-9]{32}$') {
        throw 'Select the repair folder beside the original installation directory.'
    }
    Assert-InstallerDirectory $restoreRoot
    $receipt = Get-Item -LiteralPath (Join-Path $restoreRoot 'repair.json') -Force -ErrorAction Stop
    if ($receipt.PSIsContainer -or ($receipt.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $receipt.Length -gt 64KB) {
        throw 'The repair record is invalid.'
    }
    $record = [IO.File]::ReadAllText($receipt.FullName, [Text.Encoding]::UTF8) | ConvertFrom-Json
    if ($record.version -ne 1 -or [string]$record.install_directory -ne $InstallDirectory -or
        [string]$record.manifest_sha256 -ne $manifestHash) {
        throw 'The repair record does not match this installation and package.'
    }
    $previous = Join-Path $restoreRoot 'previous'
    $lease = Enter-InstallerLock $InstallDirectory
    try {
        if (Test-Path -LiteralPath $removalDirectory) { throw 'Finish the interrupted -Uninstall with the original package before restoring this program path.' }
        Assert-OriginalPackage $previous $packageTree $manifestHash
        Move-InstallerDirectory $previous $InstallDirectory
    } finally {
        $lease.ReleaseMutex()
        $lease.Dispose()
    }
    Write-Host "Restored the previous installation to $InstallDirectory."
    return
}
$rollbackTree = $packageTree
$rollbackHash = $manifestHash
$upgradeSource = $null
if ($UpgradeFrom) {
    $upgradeSource = [WaypointInstallerPathV2]::ResolveDirectory([IO.Path]::GetFullPath((Join-Path $UpgradeFrom 'app')))
    $upgradePrefix = $upgradeSource.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
    if ($upgradeSource.Equals($InstallDirectory, [StringComparison]::OrdinalIgnoreCase) -or
        $upgradeSource.StartsWith($destinationPrefix, [StringComparison]::OrdinalIgnoreCase) -or
        $InstallDirectory.StartsWith($upgradePrefix, [StringComparison]::OrdinalIgnoreCase)) {
        throw 'Extract the previous package separately from the installation directory.'
    }
    $rollbackTree = Get-InstallerTree $upgradeSource
    $upgradeManifestPath = Join-Path $upgradeSource 'package-manifest.json'
    $upgradeManifest = Read-InstallerManifest $upgradeManifestPath
    $rollbackHash = [WaypointInstallerPathV2]::Sha256File($upgradeManifestPath)
    if ($rollbackHash -eq $manifestHash) { throw 'Both packages are the same. Use -Repair with the original package.' }
    Assert-InstallerApplication $upgradeSource $upgradeManifest
}
$runtimeCaches = [Collections.Generic.List[string]]::new()
if ($replacing) { Assert-OriginalPackage $InstallDirectory $rollbackTree $rollbackHash $null $runtimeCaches }

# Refuse to start a large copy when the destination cannot hold the package
# plus a small reserve. Free space may still change after this check.
function Assert-InstallSpace([UInt64]$PackageBytes, [UInt64]$AvailableBytes) {
    <#
    .SYNOPSIS
    Require sufficient available storage for the package and the existing installer reserve.
    .PARAMETER PackageBytes
    Total package bytes.
    .PARAMETER AvailableBytes
    Observed available destination bytes.
    .OUTPUTS
    None. Throws if the destination capacity cannot cover the required bytes.
    #>
    $reserve = [UInt64](512MB)
    if ($PackageBytes -gt [UInt64]::MaxValue - $reserve -or $AvailableBytes -lt ($PackageBytes + $reserve)) {
        throw "Insufficient destination disk space. The package requires $PackageBytes bytes plus a 512 MiB reserve; $AvailableBytes bytes are available."
    }
}
$existingDestination = $InstallDirectory
while (-not (Test-Path -LiteralPath $existingDestination -PathType Container)) {
    $existingDestination = [IO.Path]::GetDirectoryName($existingDestination)
    if (-not $existingDestination) { throw 'Could not determine the destination disk.' }
}
try {
    $sourceBytes = [UInt64]((Get-ChildItem -LiteralPath $source -File -Force -Recurse -ErrorAction Stop | Measure-Object -Property Length -Sum).Sum)
    $freeBytes = [WaypointInstallerPathV2]::AvailableBytes($existingDestination)
    Assert-InstallSpace $sourceBytes $freeBytes
} catch { throw "Could not confirm sufficient installation space; nothing was copied. $($_.Exception.Message)" }
$shortcut = $null
if (-not $NoShortcut -and -not $replacing) {
    $shortcut = Get-WaypointShortcutPath ([Environment]::GetFolderPath([Environment+SpecialFolder]::Programs))
    if (Test-Path -LiteralPath $shortcut) { throw 'The Smart Jobseeker Start Menu shortcut already exists; it will not be overwritten.' }
}

[IO.Directory]::CreateDirectory($destinationParent) | Out-Null
Assert-InstallerDirectory $destinationParent
$transaction = Join-Path $destinationParent ('.smart-jobseeker-install-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $transaction -ErrorAction Stop | Out-Null
Assert-InstallerDirectory $transaction
$stage = Join-Path $transaction 'app'
$previous = Join-Path $transaction 'previous'
[IO.Directory]::CreateDirectory($stage) | Out-Null
$previousMoved = $false
$lease = $null
try {
    $lease = Enter-InstallerLock $InstallDirectory
    if (Test-Path -LiteralPath $removalDirectory) { throw 'Finish the interrupted -Uninstall with the original package before installing at this path.' }
    # Enumerate with Force: wildcard expansion otherwise omits hidden package
    # entries, including dependencies that were verified above.
    foreach ($item in @(Get-ChildItem -LiteralPath $source -Force -ErrorAction Stop)) {
        Copy-Item -LiteralPath $item.FullName -Destination $stage -Recurse -Force -ErrorAction Stop
    }
    $stagedTree = Get-InstallerTree $stage $packageTree
    if ($stagedTree.Count -ne $packageTree.Count -or
        [WaypointInstallerPathV2]::Sha256File((Join-Path $stage 'package-manifest.json')) -ne $manifestHash) {
        throw 'The staged application is incomplete or its manifest changed.'
    }
    # Verify the application that will be published before moving any existing
    # installation or updating its launcher.
    Assert-InstallerApplication $stage $manifest
    foreach ($entry in (@($pythonFiles) + @($officeFiles) + @($llamaFiles) + @($chromiumFiles) + @($vcrtFiles))) {
        $file = Join-Path $stage $entry.Name
        if (-not (Test-Path -LiteralPath $file -PathType Leaf) -or [WaypointInstallerPathV2]::Sha256File($file) -ne $entry.Value) {
            throw "Installed dependency file is missing or damaged: $($entry.Name)."
        }
    }
    if ($replacing) {
        $runtimeCaches.Clear()
        Assert-OriginalPackage $InstallDirectory $rollbackTree $rollbackHash $upgradeSource $runtimeCaches
        Assert-InstallerIdle $InstallDirectory
        $record = @{version=1; install_directory=$InstallDirectory; manifest_sha256=$rollbackHash}
        $bytes = [Text.Encoding]::UTF8.GetBytes(($record | ConvertTo-Json -Compress))
        $stream = [IO.File]::Open((Join-Path $transaction 'repair.json'), [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
        try {
            $stream.Write($bytes, 0, $bytes.Length)
            $stream.Flush($true)
        } finally { $stream.Dispose() }
        Preserve-InstallerRuntimeCaches $InstallDirectory $rollbackTree $runtimeCaches (Join-Path $transaction 'python-cache')
        Move-InstallerDirectory $InstallDirectory $previous
        $previousMoved = $true
    }
    Move-InstallerDirectory $stage $InstallDirectory
} catch {
    $failure = $_.Exception.Message
    if ($previousMoved) {
        if (-not (Test-Path -LiteralPath $InstallDirectory)) {
            try {
                Assert-OriginalPackage $previous $rollbackTree $rollbackHash
                Move-InstallerDirectory $previous $InstallDirectory
                $failure += ' The previous installation was restored.'
            } catch {
                $failure += " Automatic restore failed. $($_.Exception.Message)"
            }
        }
        if (Test-Path -LiteralPath $previous) {
            $failure += " The previous files are in $previous. Use the previous package with -RestoreFrom $transaction after the original path is free."
        }
    }
    throw "Installation did not finish. Working files are in $transaction. $failure"
} finally {
    if ($lease) {
        $lease.ReleaseMutex()
        $lease.Dispose()
    }
}

if ($replacing) {
    Write-Host "Previous program files are retained in $previous."
} else {
    try {
        Assert-InstallerDirectory $transaction
        [IO.Directory]::Delete($transaction, $false)
    } catch { Write-Warning "The application is installed. The staging directory remains at $transaction." }
}
if ($shortcut) {
    try {
        if (Test-Path -LiteralPath $shortcut) { throw 'A shortcut now exists at the requested path.' }
        $shell = New-Object -ComObject WScript.Shell
        $link = $shell.CreateShortcut($shortcut)
        $link.TargetPath = Join-Path $InstallDirectory 'SmartJobseeker.exe'
        $link.WorkingDirectory = $InstallDirectory
        $link.Description = $shortcutDescription
        $link.Save()
    } catch { Write-Warning "The application is installed. Creating its shortcut failed. $($_.Exception.Message)" }
}
Write-Host "Smart Jobseeker is installed at $InstallDirectory. Start SmartJobseeker.exe to open the local workspace."
