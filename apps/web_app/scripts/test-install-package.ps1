$ErrorActionPreference = 'Stop'
foreach ($module in @('Microsoft.PowerShell.Management','Microsoft.PowerShell.Utility','Microsoft.PowerShell.Security')) {
    Import-Module -Name (Join-Path $PSHOME ('Modules/' + $module + '/' + $module + '.psd1')) -ErrorAction Stop
}
$sourceInstaller = Join-Path $PSScriptRoot 'install-package.ps1'
$tokens = $null
$parseErrors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($sourceInstaller, [ref]$tokens, [ref]$parseErrors)
if ($parseErrors.Count) { throw 'Installer could not be parsed.' }
$spaceCheck = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Assert-InstallSpace' }, $true)
if (-not $spaceCheck) { throw 'Installer disk-space check is missing.' }
Invoke-Expression $spaceCheck.Extent.Text
Assert-InstallSpace 100 ([UInt64](512MB) + 100)
$rejectedSpace = $false
try { Assert-InstallSpace 100 ([UInt64](512MB) + 99) } catch { $rejectedSpace = $_.Exception.Message -match 'Insufficient destination disk space' }
if (-not $rejectedSpace) { throw 'Insufficient disk space was not rejected.' }
$rejectedOverflow = $false
try { Assert-InstallSpace ([UInt64]::MaxValue) ([UInt64]::MaxValue) } catch { $rejectedOverflow = $true }
if (-not $rejectedOverflow) { throw 'Overflowing package size was not rejected.' }

function Assert-InstallerEnumerationDisposal($InstallerAst, [string]$Root) {
    $definition = $InstallerAst.Find({
        param($node)
        $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Get-InstallerDirectoryPrefix'
    }, $true)
    if (-not $definition) { throw 'Installer directory prefix helper is missing.' }
    $enumeration = '[IO.Directory]::EnumerateFileSystemEntries($Directory).GetEnumerator()'
    if (-not $definition.Extent.Text.Contains($enumeration)) { throw 'Installer directory enumeration is missing.' }
    & {
        function New-FixtureDirectoryCursor([string[]]$Entries, [int]$FailAt = -1) {
            $cursor = [pscustomobject]@{ Entries=$Entries; Index=-1; Disposed=$false; FailAt=$FailAt }
            Add-Member -InputObject $cursor -MemberType ScriptMethod -Name MoveNext -Value {
                $this.Index++
                if ($this.Index -eq $this.FailAt) { throw 'Fictional enumeration error' }
                return ($this.Index -lt $this.Entries.Count)
            }
            Add-Member -InputObject $cursor -MemberType ScriptProperty -Name Current -Value { $this.Entries[$this.Index] }
            Add-Member -InputObject $cursor -MemberType ScriptMethod -Name Dispose -Value { $this.Disposed = $true }
            return $cursor
        }
        Invoke-Expression $definition.Extent.Text.Replace($enumeration, '$cursor')
        foreach ($failAt in @(-1, 0)) {
            $cursor = New-FixtureDirectoryCursor @('one', 'two', 'three') $failAt
            $failed = $false
            try { $entries = @(Get-InstallerDirectoryPrefix 'unused' 2) }
            catch {
                if ($_.Exception.Message -notmatch 'Fictional enumeration error') { throw }
                $failed = $true
            }
            if (-not $cursor.Disposed -or $failed -ne ($failAt -eq 0)) {
                throw 'Installer did not consistently dispose its directory enumerator.'
            }
            if (-not $failed -and ($cursor.Index -ne 1 -or ($entries -join ',') -ne 'one,two')) {
                throw 'Installer directory enumeration exceeded its requested prefix.'
            }
        }
        foreach ($scan in @(
            @{ name='Test-InstallerPythonCache'; path='$Path' },
            @{ name='Get-InstallerTree'; path='$pending.Pop()' }
        )) {
            $scanner = $InstallerAst.Find({
                param($node)
                $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $scan.name
            }, $true)
            $call = '[IO.Directory]::EnumerateFileSystemEntries(' + $scan.path + ').GetEnumerator()'
            if (-not $scanner -or -not $scanner.Extent.Text.Contains($call)) {
                throw "Installer scan is missing an owned enumerator: $($scan.name)"
            }
            Invoke-Expression $scanner.Extent.Text.Replace($call, '$cursor')
        }
        function Assert-InstallerDirectory([string]$Directory) {
            if (-not [IO.Directory]::Exists($Directory)) { throw 'Expected an existing scan fixture.' }
        }
        $fixture = Join-Path $Root 'enumeration-disposal'
        [IO.Directory]::CreateDirectory($fixture) | Out-Null
        $unexpected = Join-Path $fixture 'unexpected.txt'
        [IO.File]::WriteAllText($unexpected, 'Fictional unrecognized member')
        $parent = [IO.Path]::Combine('dependencies', 'python', 'Lib')
        $expected = @{}
        $expected[$parent] = $true
        $cache = [IO.Path]::Combine($parent, '__pycache__')
        $cursor = New-FixtureDirectoryCursor @($unexpected, 'unreachable')
        if ((Test-InstallerPythonCache $fixture $cache $expected) -or -not $cursor.Disposed -or $cursor.Index -ne 0) {
            throw 'Rejecting a Python cache must release the directory scan.'
        }
        $cursor = New-FixtureDirectoryCursor @($unexpected, 'unreachable')
        $rejected = $false
        try { $null = Get-InstallerTree $fixture @{} $null }
        catch {
            if ($_.Exception.Message -notmatch 'outside this package inventory') { throw }
            $rejected = $true
        }
        if (-not $rejected -or -not $cursor.Disposed -or $cursor.Index -ne 0) {
            throw 'Rejecting a program tree must release the directory scan.'
        }
    }
}

function Assert-InstallerMoveRetries($InstallerAst, [string]$Root) {
    $definition = $InstallerAst.Find({
        param($node)
        $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Move-InstallerDirectory'
    }, $true)
    if (-not $definition) { throw 'Installer rename helper is missing.' }
    $rename = '[IO.Directory]::Move($Directory, $Destination)'
    if (-not $definition.Extent.Text.Contains($rename)) { throw 'Installer rename call is missing.' }
    & {
        $injected = @'
$state.Attempts++
if ($state.Attempts -le $case.Errors.Count) {
    if ($case.Occupy) {
        [IO.Directory]::CreateDirectory($Destination) | Out-Null
        [IO.File]::WriteAllText((Join-Path $Destination 'claimed.txt'), 'A different directory')
    }
    throw [IO.IOException]::new('Fictional Windows rename error', $case.Errors[($state.Attempts - 1)])
}
[IO.Directory]::Move($Directory, $Destination)
'@
        Invoke-Expression $definition.Extent.Text.Replace($rename, $injected)
        function Assert-InstallerDirectory([string]$Directory) {
            if (-not [IO.Directory]::Exists($Directory)) { throw 'Expected an existing fixture directory.' }
            $state.PathChecks++
        }
        function Start-Sleep([int]$Milliseconds) { $state.Delays.Add($Milliseconds) }
        $scenarios = @(
            @{Name='transient'; Errors=@(0x80070005,0x80070020,0x80070021); Attempts=4; Delays='100,200,400'; succeeds=$true},
            @{Name='persistent'; Errors=@(0x80070020) * 5; Attempts=5; Delays='100,200,400,800'},
            @{Name='permanent'; Errors=@(0x80070003); Attempts=1; Delays=''},
            @{Name='occupied'; Errors=@(0x80070005); Attempts=1; Delays=''; Occupy=$true}
        )
        foreach ($case in $scenarios) {
            $source = Join-Path $Root ("rename-" + $case.Name)
            $destination = $source + '-destination'
            [IO.Directory]::CreateDirectory($source) | Out-Null
            [IO.File]::WriteAllText((Join-Path $source 'original.txt'), 'Original fixture')
            $state = @{Attempts=0; PathChecks=0; Delays=[Collections.Generic.List[int]]::new()}
            $moved = $false
            try { Move-InstallerDirectory $source $destination; $moved = $true }
            catch { if ($_.Exception.Message -notmatch 'Fictional Windows rename error') { throw } }
            if ($moved -ne [bool]$case.succeeds -or $state.Attempts -ne $case.Attempts -or
                $state.PathChecks -ne 2 * $case.Attempts -or ($state.Delays -join ',') -ne $case.Delays) {
                throw "Unexpected installer rename result for $($case.Name)."
            }
            $preserved = if ($moved) { $destination } else { $source }
            if ([IO.File]::ReadAllText((Join-Path $preserved 'original.txt')) -ne 'Original fixture') {
                throw "Installer rename lost the original file for $($case.Name)."
            }
            if ($case.Occupy -and [IO.File]::ReadAllText((Join-Path $destination 'claimed.txt')) -ne 'A different directory') {
                throw 'Installer rename overwrote an unrelated destination.'
            }
        }
    }
}

$targetPath = Join-Path $PSScriptRoot '../../../target'
New-Item -ItemType Directory -Path $targetPath -Force | Out-Null
$targetRoot = (Resolve-Path -LiteralPath $targetPath).Path
$testRoot = Join-Path $targetRoot ('waypoint-installer-fixture-' + [guid]::NewGuid())
New-Item -ItemType Directory -Path $testRoot | Out-Null
try {
    Assert-InstallerEnumerationDisposal $ast $testRoot
    Assert-InstallerMoveRetries $ast $testRoot
    $shortcutFunction = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq 'Get-WaypointShortcutPath' }, $true)
    if (-not $shortcutFunction) { throw 'Start Menu shortcut path helper is missing.' }
    Invoke-Expression $shortcutFunction.Extent.Text
    $redirectedPrograms = Join-Path $testRoot 'Redirected Programs'
    New-Item -ItemType Directory -Path $redirectedPrograms | Out-Null
    if ((Get-WaypointShortcutPath $redirectedPrograms) -ne (Join-Path $redirectedPrograms 'Smart Jobseeker.lnk')) { throw 'Redirected Programs folder was not used.' }
    $actualPrograms = [Environment]::GetFolderPath([Environment+SpecialFolder]::Programs)
    if ((Get-WaypointShortcutPath $actualPrograms) -ne (Join-Path $actualPrograms 'Smart Jobseeker.lnk')) { throw 'The current Windows Programs folder was not accepted.' }
    foreach ($badPath in @('', 'relative', (Join-Path $testRoot 'missing'))) {
        $rejected = $false
        try { Get-WaypointShortcutPath $badPath | Out-Null } catch { $rejected = $true }
        if (-not $rejected) { throw 'Unavailable Programs folder was accepted.' }
    }
    $installer = Join-Path $testRoot 'install.ps1'
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'install-package.ps1') -Destination $installer
    $app = Join-Path $testRoot 'app'
    $pythonMembers = @('dependencies/python/python.exe', 'dependencies/python/python315.dll', 'dependencies/python/Lib/fixture.py')
    $officeMembers = @('dependencies/libreoffice/program/soffice.com', 'dependencies/libreoffice/LICENSE.html',
        'dependencies/libreoffice/program/python313.dll', 'dependencies/libreoffice/program/louno.ini',
        'dependencies/libreoffice/program/uno.py',
        'dependencies/libreoffice/share/extensions/dict-fixture/pythonpath/fixture.py')
    $llamaMembers = @('llama-server.exe', 'llama-server-impl.dll', 'ggml-vulkan.dll', 'mtmd.dll', 'LICENSE', 'LICENSE-LLVM-OpenMP') |
        ForEach-Object { 'dependencies/llama-cpp/' + $_ }
    foreach ($name in (@('SmartJobseeker.exe', 'libcrypto-test.dll', 'dependencies/chromium/chrome.exe', 'dependencies/chromium/LICENSES.chromium.html') + $pythonMembers + $officeMembers + $llamaMembers)) {
        $file = Join-Path $app $name
        New-Item -ItemType Directory -Path (Split-Path -Parent $file) -Force | Out-Null
        [IO.File]::WriteAllText($file, "fictional fixture: $name")
    }
    $hiddenRuntime = Join-Path $app 'dependencies/libreoffice/program/hidden.dll'
    [IO.File]::WriteAllText($hiddenRuntime, 'fictional hidden runtime')
    (Get-Item -LiteralPath $hiddenRuntime -Force).Attributes = [IO.FileAttributes]::Hidden
    $hiddenTop = Join-Path $app 'hidden-top.txt'
    [IO.File]::WriteAllText($hiddenTop, 'fictional hidden package file')
    (Get-Item -LiteralPath $hiddenTop -Force).Attributes = [IO.FileAttributes]::Hidden
    function Hash([string]$name) { (Get-FileHash -LiteralPath (Join-Path $app $name) -Algorithm SHA256).Hash.ToLowerInvariant() }
    $pythonFiles = @{}
    foreach ($name in $pythonMembers) { $pythonFiles[$name] = Hash $name }
    $officeFiles = @{'dependencies/libreoffice/program/hidden.dll' = (Hash 'dependencies/libreoffice/program/hidden.dll')}
    foreach ($name in $officeMembers) { $officeFiles[$name] = Hash $name }
    $cacheMember = 'dependencies/python/Lib/__pycache__/fixture.cpython-315.pyc'
    $officeCaches = @('dependencies/libreoffice/program/__pycache__/uno.cpython-313.pyc',
        'dependencies/libreoffice/share/extensions/dict-fixture/pythonpath/__pycache__/fixture.cpython-313.pyc')
    $officeDeploymentCache = 'dependencies/libreoffice/share/uno_packages/cache/uno_packages'
    function Write-FixturePythonCache([string]$Destination, [string]$Member = $cacheMember) {
        $file = Join-Path $Destination $Member
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file)) | Out-Null
        [IO.File]::WriteAllText($file, 'fictional Python cache bytes')
        return $file
    }
    function Assert-InstallerRefusal([scriptblock]$Operation, [string]$Pattern) {
        try { & $Operation } catch {
            if ($_.Exception.Message -notmatch $Pattern) { throw }
            return
        }
        throw "Expected installer refusal matching $Pattern"
    }
    $vcrtFiles = @{}
    $runtimeCatalog = Get-Content -LiteralPath (Join-Path $PSScriptRoot '../windows-runtime-artifacts.json') -Raw | ConvertFrom-Json
    foreach ($entry in $runtimeCatalog.msvc.files.PSObject.Properties) {
        [IO.File]::WriteAllText((Join-Path $app $entry.Name), "fictional runtime: $($entry.Name)")
        $vcrtFiles[$entry.Name] = Hash $entry.Name
    }
    $llamaFiles = @{}
    foreach ($name in $llamaMembers) { $llamaFiles[$name] = Hash $name }
    $manifest = @{
        vcrt_files = $vcrtFiles
        executable_sha256 = Hash 'SmartJobseeker.exe'
        openssl_dll = 'libcrypto-test.dll'
        openssl_sha256 = Hash 'libcrypto-test.dll'
        python_files = $pythonFiles
        chromium_files = @{
            'dependencies/chromium/chrome.exe' = (Hash 'dependencies/chromium/chrome.exe')
            'dependencies/chromium/LICENSES.chromium.html' = (Hash 'dependencies/chromium/LICENSES.chromium.html')
        }
        llama_cpp_files = $llamaFiles
        libreoffice_files = $officeFiles
    }
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    $nested = Join-Path $app 'nested-install'
    $rejected = $false
    try { & $installer -InstallDirectory $nested -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'outside the extracted package') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $nested)) { throw 'An installation inside the package was not rejected before copying.' }
    $rejected = $false
    try { & $installer -InstallDirectory $nested.ToUpperInvariant() -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'outside the extracted package') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $nested)) { throw 'Case-insensitive source containment was not enforced.' }
    # The junction itself is removed without recursion before fixture cleanup.
    $junction = Join-Path $testRoot 'source-alias'
    New-Item -ItemType Junction -Path $junction -Target $app | Out-Null
    try {
        $aliasedNested = Join-Path $junction 'nested-through-junction'
        $rejected = $false
        try { & $installer -InstallDirectory $aliasedNested -NoShortcut } catch {
            if ($_.Exception.Message -notmatch 'outside the extracted package') { throw }
            $rejected = $true
        }
        if (-not $rejected -or (Test-Path -LiteralPath $aliasedNested)) { throw 'Junction into the package was not rejected.' }
    } finally {
        [IO.Directory]::Delete($junction)
    }
    $aliasPackage = Join-Path $testRoot 'alias-package'
    New-Item -ItemType Directory -Path $aliasPackage | Out-Null
    Copy-Item -LiteralPath $installer -Destination (Join-Path $aliasPackage 'install.ps1')
    $sourceLink = Join-Path $aliasPackage 'app'
    New-Item -ItemType Junction -Path $sourceLink -Target $app | Out-Null
    try {
        $rejected = $false
        try { & (Join-Path $aliasPackage 'install.ps1') -InstallDirectory (Join-Path $app 'nested-real-source') -NoShortcut } catch {
            if ($_.Exception.Message -notmatch 'outside the extracted package') { throw }
            $rejected = $true
        }
        if (-not $rejected -or (Test-Path -LiteralPath (Join-Path $app 'nested-real-source'))) { throw 'Aliased source containment was not enforced.' }
    } finally {
        [IO.Directory]::Delete($sourceLink)
    }
    $other = Join-Path $testRoot 'other-target'
    New-Item -ItemType Directory -Path $other | Out-Null
    $otherLink = Join-Path $testRoot 'other-alias'
    New-Item -ItemType Junction -Path $otherLink -Target $other | Out-Null
    try {
        & $installer -InstallDirectory (Join-Path $otherLink 'installed') -NoShortcut
        if (-not (Test-Path -LiteralPath (Join-Path $other 'installed/SmartJobseeker.exe'))) { throw 'Safe junction destination did not install.' }
    } finally {
        [IO.Directory]::Delete($otherLink)
    }
    $sibling = Join-Path $testRoot 'app2'
    & $installer -InstallDirectory $sibling -NoShortcut
    if (-not (Test-Path -LiteralPath (Join-Path $sibling 'SmartJobseeker.exe') -PathType Leaf)) { throw 'A sibling with a similar prefix was incorrectly rejected.' }
    $installed = Join-Path $testRoot 'installed'
    & $installer -InstallDirectory $installed -NoShortcut
    if (-not (Test-Path -LiteralPath (Join-Path $installed 'msvcp140.dll') -PathType Leaf)) { throw 'App-local Microsoft runtime was not copied.' }
    [IO.File]::WriteAllText((Join-Path $app 'msvcp140.dll'), 'damaged')
    $rejected = $false
    try { & $installer -InstallDirectory (Join-Path $testRoot 'damaged-vcrt') -NoShortcut } catch { $rejected = $_.Exception.Message -match 'Microsoft runtime file is missing or damaged' }
    if (-not $rejected -or (Test-Path -LiteralPath (Join-Path $testRoot 'damaged-vcrt'))) { throw 'Damaged Microsoft runtime was accepted.' }
    [IO.File]::WriteAllText((Join-Path $app 'msvcp140.dll'), 'fictional runtime: msvcp140.dll')
    if (-not (Test-Path -LiteralPath (Join-Path $installed 'dependencies/libreoffice/program/soffice.com') -PathType Leaf)) { throw 'Bundled converter was not copied.' }
    if (-not (Test-Path -LiteralPath (Join-Path $installed 'dependencies/libreoffice/program/hidden.dll') -PathType Leaf) -or
        -not (Test-Path -LiteralPath (Join-Path $installed 'hidden-top.txt') -PathType Leaf)) { throw 'Hidden package files were not copied.' }
    if (-not (Test-Path -LiteralPath (Join-Path $installed 'dependencies/llama-cpp/llama-server.exe') -PathType Leaf)) { throw 'Bundled local runtime was not copied.' }
    if (-not (Test-Path -LiteralPath (Join-Path $installed 'dependencies/chromium/chrome.exe') -PathType Leaf)) { throw 'Bundled browser was not copied.' }
    $extraBrowserFile = Join-Path $app 'dependencies/chromium/unlisted.dll'
    [IO.File]::WriteAllText($extraBrowserFile, 'unlisted fixture')
    $rejected = $false
    try { & $installer -InstallDirectory (Join-Path $testRoot 'unlisted-browser') -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'unlisted file') { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw 'An unlisted browser file was not rejected.' }
    Remove-Item -LiteralPath $extraBrowserFile
    [IO.File]::WriteAllText((Join-Path $app 'dependencies/chromium/chrome.exe'), 'damaged')
    $rejected = $false
    try { & $installer -InstallDirectory (Join-Path $testRoot 'damaged-browser') -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'missing or damaged') { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw 'A damaged browser was not rejected.' }
    [IO.File]::WriteAllText((Join-Path $app 'dependencies/chromium/chrome.exe'), 'fictional fixture: dependencies/chromium/chrome.exe')
    $runtimeLink = Join-Path $app 'dependencies/llama-cpp/linked-directory'
    New-Item -ItemType Junction -Path $runtimeLink -Target $other | Out-Null
    try {
        $linkedDestination = Join-Path $testRoot 'linked-llama'
        $rejected = $false
        try { & $installer -InstallDirectory $linkedDestination -NoShortcut } catch {
            if ($_.Exception.Message -notmatch 'unexpected file or link') { throw }
            $rejected = $true
        }
        if (-not $rejected -or (Test-Path -LiteralPath $linkedDestination)) { throw 'An Llama link was not rejected.' }
    } finally {
        [IO.Directory]::Delete($runtimeLink)
    }
    $unlistedLlama = Join-Path $app 'dependencies/llama-cpp/unlisted.dll'
    [IO.File]::WriteAllText($unlistedLlama, 'unlisted fixture')
    $unlistedDestination = Join-Path $testRoot 'unlisted-llama'
    $rejected = $false
    try { & $installer -InstallDirectory $unlistedDestination -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'unexpected file or link') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $unlistedDestination)) { throw 'An unlisted Llama file was not rejected.' }
    Remove-Item -LiteralPath $unlistedLlama
    $llamaLicenseHash = $manifest.llama_cpp_files['dependencies/llama-cpp/LICENSE']
    $manifest.llama_cpp_files.Remove('dependencies/llama-cpp/LICENSE')
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    $missingLlama = Join-Path $testRoot 'missing-llama-license'
    $rejected = $false
    try { & $installer -InstallDirectory $missingLlama -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'incomplete llama.cpp') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $missingLlama)) { throw 'Missing Llama license was not rejected.' }
    $manifest.llama_cpp_files['dependencies/llama-cpp/LICENSE'] = $llamaLicenseHash
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    [IO.File]::WriteAllText((Join-Path $app 'dependencies/llama-cpp/llama-server.exe'), 'damaged')
    $damagedLlama = Join-Path $testRoot 'damaged-llama'
    $rejected = $false
    try { & $installer -InstallDirectory $damagedLlama -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'file is damaged') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $damagedLlama)) { throw 'Damaged Llama runtime was not rejected.' }
    [IO.File]::WriteAllText((Join-Path $app 'dependencies/llama-cpp/llama-server.exe'), 'fictional fixture: dependencies/llama-cpp/llama-server.exe')
    $licenseHash = $manifest.libreoffice_files['dependencies/libreoffice/LICENSE.html']
    $manifest.libreoffice_files.Remove('dependencies/libreoffice/LICENSE.html')
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    $missingLicense = Join-Path $testRoot 'missing-license'
    $rejected = $false
    try { & $installer -InstallDirectory $missingLicense -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'incomplete LibreOffice') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $missingLicense)) { throw 'Missing license was not rejected before installation.' }
    $manifest.libreoffice_files['dependencies/libreoffice/LICENSE.html'] = $licenseHash
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    [IO.File]::WriteAllText((Join-Path $app 'dependencies/libreoffice/program/soffice.com'), 'damaged')
    $failedDestination = Join-Path $testRoot 'damaged-install'
    $rejected = $false
    try { & $installer -InstallDirectory $failedDestination -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'missing or damaged') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $failedDestination)) { throw 'Damaged converter was not rejected before installation.' }
    Remove-Item -LiteralPath (Join-Path $app 'dependencies/libreoffice/program/soffice.com')
    Remove-Item -LiteralPath (Join-Path $app 'dependencies/libreoffice/LICENSE.html')
    $manifest.libreoffice_files = @{}
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    $withoutOffice = Join-Path $testRoot 'without-office'
    & $installer -InstallDirectory $withoutOffice -NoShortcut
    if (-not (Test-Path -LiteralPath (Join-Path $withoutOffice 'SmartJobseeker.exe') -PathType Leaf)) { throw 'Package without the optional converter did not install.' }
    $llamaSource = [IO.Path]::GetFullPath((Join-Path $app 'dependencies/llama-cpp'))
    $llamaSaved = [IO.Path]::GetFullPath((Join-Path $testRoot 'saved-llama'))
    $fixturePrefix = $testRoot.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
    if (-not $llamaSource.StartsWith($fixturePrefix, [StringComparison]::OrdinalIgnoreCase) -or -not $llamaSaved.StartsWith($fixturePrefix, [StringComparison]::OrdinalIgnoreCase)) { throw 'Runtime fixture paths escaped the test directory.' }
    $savedLlamaInventory = $manifest.llama_cpp_files
    Move-Item -LiteralPath $llamaSource -Destination $llamaSaved
    try {
        $manifest.llama_cpp_files = @{}
        $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
        $withoutLlama = Join-Path $testRoot 'without-llama'
        & $installer -InstallDirectory $withoutLlama -NoShortcut
        if (Test-Path -LiteralPath (Join-Path $withoutLlama 'dependencies/llama-cpp')) { throw 'An omitted runtime was unexpectedly installed.' }
    } finally {
        Move-Item -LiteralPath $llamaSaved -Destination $llamaSource
        $manifest.llama_cpp_files = $savedLlamaInventory
        $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $app 'package-manifest.json') -Encoding UTF8
    }

    $retired = Join-Path $app 'dependencies/retired-engine'
    $retiredDestination = Join-Path $testRoot 'retired-package'
    New-Item -ItemType Directory -Path $retired | Out-Null
    try {
        Assert-InstallerRefusal { & $installer -InstallDirectory $retiredDestination -NoShortcut } 'unlisted dependency component'
        if (Test-Path -LiteralPath $retiredDestination) { throw 'A retired runtime reached the destination.' }
    } finally {
        [IO.Directory]::Delete($retired)
    }

    # A normal checkout can keep the fixture short. Exercise a native path
    # beyond MAX_PATH without changing the host's long-path configuration.
    $deepParent = Join-Path $testRoot ('a' * 110)
    $deepPath = Join-Path $deepParent ('b' * 110)
    [IO.Directory]::CreateDirectory($deepPath) | Out-Null
    try {
        if ($deepPath.Length -le 260 -or
            -not [WaypointInstallerPathV2]::ResolveDirectory($deepPath).Equals($deepPath, [StringComparison]::OrdinalIgnoreCase) -or
            [WaypointInstallerPathV2]::AvailableBytes($deepPath) -le 0) {
            throw 'Native directory checks failed on a long installation path.'
        }
    } finally {
        [IO.Directory]::Delete($deepPath)
        [IO.Directory]::Delete($deepParent)
    }

    function Get-FixtureRepairFolder([string]$Destination) {
        $folders = @(Get-ChildItem -LiteralPath $testRoot -Directory -Filter '.smart-jobseeker-install-*' | Where-Object {
            $receipt = Join-Path $_.FullName 'repair.json'
            (Test-Path -LiteralPath $receipt) -and
                (Test-Path -LiteralPath (Join-Path $_.FullName 'previous') -PathType Container) -and
                ([IO.File]::ReadAllText($receipt, [Text.Encoding]::UTF8) | ConvertFrom-Json).install_directory -eq $Destination
        })
        if ($folders.Count -ne 1) { throw 'Expected one bound repair folder for the test installation.' }
        return $folders[0].FullName
    }
    $repairTarget = Join-Path $testRoot ('R' + [char]0x00E9 + 'paration locale')
    & $installer -InstallDirectory ($repairTarget + '\') -NoShortcut
    $installedPython = Join-Path $repairTarget 'dependencies/python/python.exe'
    [IO.File]::WriteAllText($installedPython, 'fictional original damaged file')
    $unowned = Join-Path $repairTarget 'Candidate notes.txt'
    [IO.File]::WriteAllText($unowned, 'fictional user file')
    $rejected = $false
    try { & $installer -InstallDirectory $repairTarget -NoShortcut -Repair } catch {
        if ($_.Exception.Message -notmatch 'outside this package inventory') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [IO.File]::ReadAllText($unowned) -ne 'fictional user file') {
        throw 'Repair touched an installation with a user file.'
    }
    Remove-Item -LiteralPath $unowned

    $legacyCache = Write-FixturePythonCache $repairTarget
    $extraCache = Join-Path ([IO.Path]::GetDirectoryName($legacyCache)) 'unlisted.cpython-315.pyc'
    [IO.File]::WriteAllText($extraCache, 'fictional foreign bytes')
    $rejected = $false
    try { & $installer -InstallDirectory $repairTarget -NoShortcut -Repair } catch {
        if ($_.Exception.Message -notmatch 'outside this package inventory') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [IO.File]::ReadAllText($extraCache) -ne 'fictional foreign bytes' -or
        [IO.File]::ReadAllText($legacyCache) -ne 'fictional Python cache bytes') {
        throw 'Repair touched an unrecognized Python cache directory.'
    }
    [IO.File]::Delete($extraCache)

    foreach ($member in $officeCaches) { $null = Write-FixturePythonCache $repairTarget $member }
    $wrongOfficeCache = Write-FixturePythonCache $repairTarget ($officeCaches[1].Replace('cpython-313', 'cpython-315'))
    Assert-InstallerRefusal { & $installer -InstallDirectory $repairTarget -NoShortcut -Repair } 'outside this package inventory'
    if ([IO.File]::ReadAllText($wrongOfficeCache) -ne 'fictional Python cache bytes') {
        throw 'Repair altered the LibreOffice cache tagged for another interpreter.'
    }
    [IO.File]::Delete($wrongOfficeCache)

    $deploymentPath = Join-Path $repairTarget $officeDeploymentCache
    [IO.Directory]::CreateDirectory($deploymentPath) | Out-Null
    $unknownDeploymentEntry = Join-Path $deploymentPath 'unlisted.txt'
    [IO.File]::WriteAllText($unknownDeploymentEntry, 'fictional extension data')
    Assert-InstallerRefusal { & $installer -InstallDirectory $repairTarget -NoShortcut -Repair } 'outside this package inventory'
    if ([IO.File]::ReadAllText($unknownDeploymentEntry) -ne 'fictional extension data') {
        throw 'Repair altered a LibreOffice deployment cache containing unknown files.'
    }
    [IO.File]::Delete($unknownDeploymentEntry)

    # Simulate corruption after copying, before the installer reports success.
    function Copy-Item {
        [CmdletBinding()]
        param([string]$LiteralPath, [string]$Destination, [switch]$Recurse, [switch]$Force)
        Microsoft.PowerShell.Management\Copy-Item @PSBoundParameters
        if ([IO.Path]::GetFileName($LiteralPath) -eq 'dependencies') {
            [IO.File]::WriteAllText((Join-Path $Destination 'dependencies/python/python.exe'), 'fictional copy damage')
        }
    }
    try {
        $copyDamage = Join-Path $testRoot 'copy-damaged'
        $rejected = $false
        try { & $installer -InstallDirectory $copyDamage -NoShortcut } catch {
            if ($_.Exception.Message -notmatch 'Installed dependency file is missing or damaged') { throw }
            $rejected = $true
        }
        if (-not $rejected -or (Test-Path -LiteralPath $copyDamage)) {
            throw 'The installer published an incomplete application.'
        }
        $rejected = $false
        try { & $installer -InstallDirectory $repairTarget -NoShortcut -Repair } catch {
            if ($_.Exception.Message -notmatch 'Installed dependency file is missing or damaged') { throw }
            $rejected = $true
        }
        if (-not $rejected -or [IO.File]::ReadAllText($installedPython) -ne 'fictional original damaged file') {
            throw 'A staging failure changed the installation being repaired.'
        }
    } finally {
        Remove-Item Function:\Copy-Item
    }
    & $installer -InstallDirectory $repairTarget -NoShortcut -Repair
    $repairFolder = Get-FixtureRepairFolder $repairTarget
    if ((Get-FileHash -LiteralPath $installedPython).Hash -ne (Hash 'dependencies/python/python.exe') -or
        [IO.File]::ReadAllText((Join-Path $repairFolder 'previous/dependencies/python/python.exe')) -ne 'fictional original damaged file' -or
        [IO.File]::ReadAllText((Join-Path (Join-Path $repairFolder 'python-cache') $cacheMember)) -ne 'fictional Python cache bytes' -or
        (Test-Path -LiteralPath $legacyCache) -or (Test-Path -LiteralPath (Join-Path (Join-Path $repairFolder 'previous') $cacheMember))) {
        throw 'Repair did not publish the verified files and retain the original.'
    }
    foreach ($member in $officeCaches) {
        if ([IO.File]::ReadAllText((Join-Path (Join-Path $repairFolder 'python-cache') $member)) -ne 'fictional Python cache bytes' -or
            (Test-Path -LiteralPath (Join-Path $repairTarget $member)) -or
            (Test-Path -LiteralPath (Join-Path (Join-Path $repairFolder 'previous') $member))) {
            throw 'Repair did not preserve LibreOffice cache bytes separately from both program trees.'
        }
    }
    if (-not [IO.Directory]::Exists((Join-Path (Join-Path $repairFolder 'python-cache') $officeDeploymentCache)) -or
        [IO.Directory]::Exists($deploymentPath) -or
        [IO.Directory]::Exists((Join-Path (Join-Path $repairFolder 'previous') $officeDeploymentCache))) {
        throw 'Repair did not separately preserve the empty LibreOffice deployment cache.'
    }
    $rejected = $false
    try { & $installer -InstallDirectory $repairTarget -NoShortcut -RestoreFrom $repairFolder } catch {
        if ($_.Exception.Message -notmatch 'already exists') { throw }
        $rejected = $true
    }
    if (-not $rejected) { throw 'Restore overwrote an existing installation.' }

    # Exercise failures at the rename boundary using disposable installer copies.
    $activation = '    Move-InstallerDirectory $stage $InstallDirectory'
    $script = [IO.File]::ReadAllText($installer)
    if ([regex]::Matches($script, [regex]::Escape($activation)).Count -ne 1) { throw 'Install activation boundary changed.' }
    $occupiedInstaller = Join-Path $testRoot 'occupied-activation.ps1'
    $createOccupant = @'
    [IO.Directory]::CreateDirectory($InstallDirectory) | Out-Null
    [IO.File]::WriteAllText((Join-Path $InstallDirectory 'foreign.txt'), 'fictional competing directory')
    Move-InstallerDirectory $stage $InstallDirectory
'@
    [IO.File]::WriteAllText($occupiedInstaller, $script.Replace($activation, $createOccupant))
    $occupiedTarget = Join-Path $testRoot 'occupied at activation'
    $rejected = $false
    try { & $occupiedInstaller -InstallDirectory $occupiedTarget -NoShortcut } catch {
        if ($_.Exception.Message -notmatch 'Installation did not finish') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [IO.File]::ReadAllText((Join-Path $occupiedTarget 'foreign.txt')) -ne 'fictional competing directory' -or
        (Test-Path -LiteralPath (Join-Path $occupiedTarget 'SmartJobseeker.exe'))) {
        throw 'Installation merged its verified stage with an occupied destination.'
    }
    $failInstaller = Join-Path $testRoot 'failed-activation.ps1'
    [IO.File]::WriteAllText($failInstaller, $script.Replace($activation, '    throw "fictional activation error"'))
    $rollbackTarget = Join-Path $testRoot 'automatic rollback'
    & $installer -InstallDirectory $rollbackTarget -NoShortcut
    $rollbackFile = Join-Path $rollbackTarget 'SmartJobseeker.exe'
    [IO.File]::WriteAllText($rollbackFile, 'fictional original executable')
    $rejected = $false
    try { & $failInstaller -InstallDirectory $rollbackTarget -NoShortcut -Repair } catch {
        if ($_.Exception.Message -notmatch 'previous installation was restored') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [IO.File]::ReadAllText($rollbackFile) -ne 'fictional original executable') {
        throw 'Activation failure did not restore the exact previous installation.'
    }

    $interruptedInstaller = Join-Path $testRoot 'interrupted-activation.ps1'
    [IO.File]::WriteAllText($interruptedInstaller, $script.Replace($activation, '    exit 73'))
    $interruptedTarget = Join-Path $testRoot ('interrupted repair ' + [char]0x00E9)
    & $installer -InstallDirectory $interruptedTarget -NoShortcut
    [IO.File]::WriteAllText((Join-Path $interruptedTarget 'SmartJobseeker.exe'), 'fictional interrupted original')
    $engine = (Get-Process -Id $PID).Path
    & $engine -NoLogo -NoProfile -NonInteractive -File $interruptedInstaller -InstallDirectory $interruptedTarget -NoShortcut -Repair
    if ($LASTEXITCODE -ne 73 -or (Test-Path -LiteralPath $interruptedTarget)) {
        throw 'The interrupted fixture did not stop between the two renames.'
    }
    $interruptedFolder = Get-FixtureRepairFolder $interruptedTarget
    $wrongDestination = Join-Path $testRoot 'unrelated installation'
    $rejected = $false
    try { & $installer -InstallDirectory $wrongDestination -NoShortcut -RestoreFrom $interruptedFolder } catch {
        if ($_.Exception.Message -notmatch 'does not match this installation') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $wrongDestination)) { throw 'A repair record restored to an unrelated path.' }
    & $installer -InstallDirectory $interruptedTarget -NoShortcut -RestoreFrom $interruptedFolder
    if ([IO.File]::ReadAllText((Join-Path $interruptedTarget 'SmartJobseeker.exe')) -ne 'fictional interrupted original' -or
        (Test-Path -LiteralPath (Join-Path $interruptedFolder 'previous'))) {
        throw 'Interrupted repair did not restore the original bytes.'
    }

    $oldPackage = Join-Path $testRoot 'previous package'
    New-Item -ItemType Directory -Path $oldPackage | Out-Null
    Copy-Item -LiteralPath $app -Destination $oldPackage -Recurse -Force
    $oldApp = Join-Path $oldPackage 'app'
    $oldInstaller = Join-Path $oldPackage 'install.ps1'
    Copy-Item -LiteralPath $installer -Destination $oldInstaller
    $oldProgram = Join-Path $oldApp 'SmartJobseeker.exe'
    [IO.File]::WriteAllText($oldProgram, 'fictional previous program')
    [IO.File]::WriteAllText((Join-Path $oldApp 'previous-only.txt'), 'fictional previous component')
    $oldManifest = $manifest.Clone()
    $oldManifest.executable_sha256 = [WaypointInstallerPathV2]::Sha256File($oldProgram)
    $oldManifestPath = Join-Path $oldApp 'package-manifest.json'
    [IO.File]::WriteAllText($oldManifestPath, ($oldManifest | ConvertTo-Json -Depth 8))
    $oldHash = [WaypointInstallerPathV2]::Sha256File($oldManifestPath)
    $newHash = [WaypointInstallerPathV2]::Sha256File((Join-Path $app 'package-manifest.json'))
    $upgradeTarget = Join-Path $testRoot ('upgrade ' + [char]0x00E9)
    & $oldInstaller -InstallDirectory $upgradeTarget -NoShortcut
    $installedManifestPath = Join-Path $upgradeTarget 'package-manifest.json'
    $oldComponent = Join-Path $upgradeTarget 'previous-only.txt'

    $rejected = $false
    try { & $installer -InstallDirectory $upgradeTarget -NoShortcut -UpgradeFrom $testRoot } catch {
        if ($_.Exception.Message -notmatch 'Both packages are the same') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [WaypointInstallerPathV2]::Sha256File($installedManifestPath) -ne $oldHash) {
        throw 'An identical upgrade source changed the previous installation.'
    }

    [IO.File]::WriteAllText($oldComponent, 'fictional local edit')
    $rejected = $false
    try { & $installer -InstallDirectory $upgradeTarget -NoShortcut -UpgradeFrom $oldPackage } catch {
        if ($_.Exception.Message -notmatch 'program file differs') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [IO.File]::ReadAllText($oldComponent) -ne 'fictional local edit') {
        throw 'Upgrade replaced a modified installation without a verified baseline.'
    }
    Copy-Item -LiteralPath (Join-Path $oldApp 'previous-only.txt') -Destination $oldComponent -Force

    foreach ($functionName in @('Get-InstallerKey','Enter-InstallerLock','Get-InstallerRemovalDirectory','Remove-InstallerShortcut')) {
        $definition = $ast.Find({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -eq $functionName }, $true)
        if (-not $definition) { throw "Installer function is missing: $functionName" }
        Invoke-Expression $definition.Extent.Text
    }
    $lease = Enter-InstallerLock ([WaypointInstallerPathV2]::ResolveDirectory($upgradeTarget))
    try {
        & $engine -NoLogo -NoProfile -NonInteractive -File $installer -InstallDirectory $upgradeTarget -NoShortcut -UpgradeFrom $oldPackage
        if ($LASTEXITCODE -ne 1 -or [WaypointInstallerPathV2]::Sha256File($installedManifestPath) -ne $oldHash) {
            throw 'A second installer changed a destination while its lock was held.'
        }
    } finally {
        $lease.ReleaseMutex()
        $lease.Dispose()
    }

    $rejected = $false
    try { & $failInstaller -InstallDirectory $upgradeTarget -NoShortcut -UpgradeFrom $oldPackage } catch {
        if ($_.Exception.Message -notmatch 'previous installation was restored') { throw }
        $rejected = $true
    }
    if (-not $rejected -or [WaypointInstallerPathV2]::Sha256File($installedManifestPath) -ne $oldHash) {
        throw 'Cross-version rollback did not restore the previous package.'
    }

    $interruptedUpgrade = Join-Path $testRoot 'interrupted upgrade'
    & $oldInstaller -InstallDirectory $interruptedUpgrade -NoShortcut
    & $engine -NoLogo -NoProfile -NonInteractive -File $interruptedInstaller -InstallDirectory $interruptedUpgrade -NoShortcut -UpgradeFrom $oldPackage
    if ($LASTEXITCODE -ne 73 -or (Test-Path -LiteralPath $interruptedUpgrade)) {
        throw 'The upgrade did not stop between the two renames.'
    }
    $upgradeRecovery = Get-FixtureRepairFolder $interruptedUpgrade
    $rejected = $false
    try { & $installer -InstallDirectory $interruptedUpgrade -NoShortcut -RestoreFrom $upgradeRecovery } catch {
        if ($_.Exception.Message -notmatch 'does not match this installation and package') { throw }
        $rejected = $true
    }
    if (-not $rejected -or (Test-Path -LiteralPath $interruptedUpgrade)) {
        throw 'The incoming package was allowed to restore a different package.'
    }
    & $oldInstaller -InstallDirectory $interruptedUpgrade -NoShortcut -RestoreFrom $upgradeRecovery
    if ([WaypointInstallerPathV2]::Sha256File((Join-Path $interruptedUpgrade 'package-manifest.json')) -ne $oldHash) {
        throw 'Interrupted upgrade did not restore the previous package.'
    }

    & $installer -InstallDirectory $upgradeTarget -NoShortcut -UpgradeFrom $oldPackage
    $retained = Join-Path (Get-FixtureRepairFolder $upgradeTarget) 'previous'
    if ([WaypointInstallerPathV2]::Sha256File($installedManifestPath) -ne $newHash -or
        [WaypointInstallerPathV2]::Sha256File((Join-Path $retained 'package-manifest.json')) -ne $oldHash -or
        (Test-Path -LiteralPath $oldComponent) -or
        [IO.File]::ReadAllText((Join-Path $retained 'previous-only.txt')) -ne 'fictional previous component') {
        throw 'Successful upgrade did not publish and preserve the two package inventories.'
    }

    # A retired runtime can exist in the verified previous tree. The new
    # installer publishes the native tree and retains that previous tree.
    $retiredMember = 'dependencies/retired-engine/engine.exe'
    $oldRuntime = Join-Path $oldApp $retiredMember
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($oldRuntime)) | Out-Null
    [IO.File]::WriteAllText($oldRuntime, 'fictional retired runtime')
    $retiredHash = [WaypointInstallerPathV2]::Sha256File($oldRuntime)
    $olderManifest = $oldManifest.Clone()
    $olderManifest.retired_runtime_files = @{$retiredMember = $retiredHash}
    [IO.File]::WriteAllText($oldManifestPath, ($olderManifest | ConvertTo-Json -Depth 8))
    $upgradeFromRetired = Join-Path $testRoot 'upgrade-from-retired'
    Copy-Item -LiteralPath $oldApp -Destination $upgradeFromRetired -Recurse -Force
    try {
        & $installer -InstallDirectory $upgradeFromRetired -NoShortcut -UpgradeFrom $oldPackage
        $savedRetired = Join-Path (Get-FixtureRepairFolder $upgradeFromRetired) ("previous/" + $retiredMember)
        if ((Test-Path -LiteralPath (Join-Path $upgradeFromRetired $retiredMember)) -or
            [WaypointInstallerPathV2]::Sha256File($savedRetired) -ne $retiredHash -or
            [WaypointInstallerPathV2]::Sha256File((Join-Path $upgradeFromRetired 'package-manifest.json')) -ne $newHash) {
            throw 'Upgrade published a retired runtime or lost its rollback bytes.'
        }
    } finally {
        [IO.File]::Delete($oldRuntime)
        [IO.Directory]::Delete([IO.Path]::GetDirectoryName($oldRuntime))
        [IO.File]::WriteAllText($oldManifestPath, ($oldManifest | ConvertTo-Json -Depth 8))
    }

    $removeTarget = Join-Path $testRoot ('remove ' + [char]0x00E9)
    & $installer -InstallDirectory $removeTarget -NoShortcut
    $removeTarget = [WaypointInstallerPathV2]::ResolveDirectory($removeTarget)
    $pendingRemoval = Get-InstallerRemovalDirectory $removeTarget
    $workspace = Join-Path $testRoot 'kept workspace'
    New-Item -ItemType Directory -Path $workspace | Out-Null
    $savedData = Join-Path $workspace 'fictional-candidate-data'
    [IO.File]::WriteAllText($savedData, 'preserve this workspace')
    $savedHash = [WaypointInstallerPathV2]::Sha256File($savedData)

    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall -Repair } 'Choose one of'
    Assert-InstallerRefusal { & $oldInstaller -InstallDirectory $removeTarget -NoShortcut -Uninstall } 'Choose the original package'
    $note = Join-Path $removeTarget 'fictional personal note.txt'
    [IO.File]::WriteAllText($note, 'preserve this file')
    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall } 'outside this package inventory'
    if ([IO.File]::ReadAllText($note) -ne 'preserve this file' -or (Test-Path -LiteralPath $pendingRemoval)) {
        throw 'Removal changed an installation with a foreign file.'
    }
    Remove-Item -LiteralPath $note
    $edited = Join-Path $removeTarget 'dependencies/python/python.exe'
    [IO.File]::WriteAllText($edited, 'fictional local bytes')
    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall } 'program file differs'
    if ([IO.File]::ReadAllText($edited) -ne 'fictional local bytes') { throw 'Removal deleted modified bytes.' }
    Copy-Item -LiteralPath (Join-Path $app 'dependencies/python/python.exe') -Destination $edited -Force

    $junction = Join-Path $removeTarget 'foreign junction'
    New-Item -ItemType Junction -Path $junction -Target $workspace | Out-Null
    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall } 'Installation trees cannot contain links'
    if (-not ((Get-Item -LiteralPath $junction -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) -or
        [WaypointInstallerPathV2]::Sha256File($savedData) -ne $savedHash) {
        throw 'Removal followed a directory link.'
    }
    [IO.Directory]::Delete($junction, $false)

    $null = Write-FixturePythonCache $removeTarget
    foreach ($member in $officeCaches) { $null = Write-FixturePythonCache $removeTarget $member }
    [IO.Directory]::CreateDirectory((Join-Path $removeTarget $officeDeploymentCache)) | Out-Null
    $moved = '        Move-InstallerDirectory $Directory $RemovalDirectory'
    $deleted = '            [IO.File]::Delete($file)'
    if ([regex]::Matches($script, [regex]::Escape($moved)).Count -ne 1 -or
        [regex]::Matches($script, [regex]::Escape($deleted)).Count -ne 1) {
        throw 'Uninstall interruption boundaries changed.'
    }
    $stoppedAfterMove = Join-Path $testRoot 'remove-interrupted-after-move.ps1'
    [IO.File]::WriteAllText($stoppedAfterMove, $script.Replace($moved, ($moved + "`r`n        exit 74")))
    & $engine -NoLogo -NoProfile -NonInteractive -File $stoppedAfterMove -InstallDirectory $removeTarget -NoShortcut -Uninstall
    $removalIdentity = Join-Path $pendingRemoval 'package-manifest.json'
    if ($LASTEXITCODE -ne 74 -or (Test-Path -LiteralPath $removeTarget) -or
        [WaypointInstallerPathV2]::Sha256File($removalIdentity) -ne $newHash) {
        throw 'The interrupted uninstall did not retain its verified program tree.'
    }
    $cacheCopies = @(Get-ChildItem -LiteralPath $testRoot -Directory -Filter '.smart-jobseeker-python-cache-*')
    if ($cacheCopies.Count -ne 1 -or
        [IO.File]::ReadAllText((Join-Path $cacheCopies[0].FullName $cacheMember)) -ne 'fictional Python cache bytes' -or
        (Test-Path -LiteralPath (Join-Path $pendingRemoval $cacheMember))) {
        throw 'Uninstall did not preserve older cache bytes outside the removal tree.'
    }
    foreach ($member in $officeCaches) {
        if ([IO.File]::ReadAllText((Join-Path $cacheCopies[0].FullName $member)) -ne 'fictional Python cache bytes' -or
            (Test-Path -LiteralPath (Join-Path $pendingRemoval $member))) {
            throw 'Uninstall did not preserve LibreOffice cache bytes outside the removal tree.'
        }
    }
    if (-not [IO.Directory]::Exists((Join-Path $cacheCopies[0].FullName $officeDeploymentCache)) -or
        [IO.Directory]::Exists((Join-Path $pendingRemoval $officeDeploymentCache))) {
        throw 'Uninstall did not separately preserve the empty LibreOffice deployment cache.'
    }
    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut } 'Finish the interrupted -Uninstall'
    if (Test-Path -LiteralPath $removeTarget) { throw 'Installation occupied a path with a pending removal.' }

    $filesBefore = @(Get-ChildItem -LiteralPath $pendingRemoval -File -Force -Recurse).Count
    $stoppedAfterDelete = Join-Path $testRoot 'remove-interrupted-after-delete.ps1'
    [IO.File]::WriteAllText($stoppedAfterDelete, $script.Replace($deleted, ($deleted + "`r`n            exit 75")))
    & $engine -NoLogo -NoProfile -NonInteractive -File $stoppedAfterDelete -InstallDirectory $removeTarget -NoShortcut -Uninstall
    if ($LASTEXITCODE -ne 75 -or @(Get-ChildItem -LiteralPath $pendingRemoval -File -Force -Recurse).Count -ne ($filesBefore - 1) -or
        [WaypointInstallerPathV2]::Sha256File($removalIdentity) -ne $newHash) {
        throw 'The partial removal did not keep the verified recovery identity.'
    }
    $unexpected = Join-Path $pendingRemoval 'new personal note.txt'
    [IO.File]::WriteAllText($unexpected, 'preserve this new file')
    Assert-InstallerRefusal { & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall } 'outside this package inventory'
    if ([IO.File]::ReadAllText($unexpected) -ne 'preserve this new file' -or -not (Test-Path -LiteralPath $removalIdentity)) {
        throw 'Retry removed foreign data or the recovery identity.'
    }
    Remove-Item -LiteralPath $unexpected
    & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall
    & $installer -InstallDirectory $removeTarget -NoShortcut -Uninstall
    if ((Test-Path -LiteralPath $removeTarget) -or (Test-Path -LiteralPath $pendingRemoval) -or
        [WaypointInstallerPathV2]::Sha256File($savedData) -ne $savedHash -or
        [WaypointInstallerPathV2]::Sha256File((Join-Path $retained 'package-manifest.json')) -ne $oldHash) {
        throw 'Completed removal left program files or changed the workspace or a recovery copy.'
    }

    $shortcutDescription = 'Smart Jobseeker local workspace'
    $shortcut = Get-WaypointShortcutPath $redirectedPrograms
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($shortcut)
    $link.Description = $shortcutDescription
    $link.TargetPath = Join-Path $upgradeTarget 'SmartJobseeker.exe'
    $link.WorkingDirectory = $upgradeTarget
    $link.Save()
    $foreignShortcutHash = [WaypointInstallerPathV2]::Sha256File($shortcut)
    Remove-InstallerShortcut $removeTarget $redirectedPrograms
    if ([WaypointInstallerPathV2]::Sha256File($shortcut) -ne $foreignShortcutHash) { throw 'Removal changed a shortcut for another installation.' }
    $link.TargetPath = Join-Path $removeTarget 'SmartJobseeker.exe'
    $link.WorkingDirectory = $removeTarget
    $link.Save()
    Remove-InstallerShortcut $removeTarget $redirectedPrograms
    if (Test-Path -LiteralPath $shortcut) { throw 'Removal left its matching Start Menu shortcut.' }

    Write-Host 'Fictional install, repair, upgrade, uninstall, rollback and interrupted recovery checks passed.'
} finally {
    if (Test-Path -LiteralPath $testRoot) {
        $resolvedFixture = (Resolve-Path -LiteralPath $testRoot).Path
        if ('WaypointInstallerPathV2' -as [type]) {
            $resolvedFixture = [WaypointInstallerPathV2]::ResolveDirectory($resolvedFixture)
            $targetRoot = [WaypointInstallerPathV2]::ResolveDirectory($targetRoot)
        }
        $targetPrefix = $targetRoot.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
        if (-not $resolvedFixture.StartsWith($targetPrefix, [StringComparison]::OrdinalIgnoreCase) -or
            [IO.Path]::GetFileName($resolvedFixture) -notlike 'waypoint-installer-fixture-*') {
            throw 'The test cleanup directory escaped the fixture scope.'
        }
        Remove-Item -LiteralPath $resolvedFixture -Recurse -Force
    }
}
