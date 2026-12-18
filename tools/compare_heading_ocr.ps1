# Windows PowerShell 5.1 exposes the WinRT types without another package.
# Only the frozen fictional screenshots are accepted. No browser or network.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Regions,
    [Parameter(Mandatory)][string]$Sections,
    [Parameter(Mandatory)][string]$Similar,
    [string]$French
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$asTask = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1'
}
function Wait-ImageOperation($Operation, [type]$ResultType) {
    $task = $asTask.MakeGenericMethod($ResultType).Invoke($null, @($Operation))
    if (!$task.Wait(10000)) { throw 'Local image reader timed out' }
    return $task.GetAwaiter().GetResult()
}

$language = [Windows.Globalization.Language,Windows.Foundation,ContentType=WindowsRuntime]::new('en-US')
$reader = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]::TryCreateFromLanguage($language)
if (!$reader) { throw 'English OCR unavailable on this host' }
$decoder = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Foundation,ContentType=WindowsRuntime]
$bitmapType = [Windows.Graphics.Imaging.SoftwareBitmap,Windows.Foundation,ContentType=WindowsRuntime]
$resultType = [Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime]

function Read-FictionalScreen([string]$Path, [string]$Digest) {
    $inputFile = Get-Item -LiteralPath $Path
    if ($inputFile.Length -gt 3MB) { throw 'Unexpected screenshot size' }
    $file = [IO.File]::OpenRead($inputFile.FullName)
    try {
        if ((Get-FileHash -InputStream $file -Algorithm SHA256).Hash -ne $Digest) {
            throw 'Screenshot differs from the frozen fictional input'
        }
        $file.Position = 0
        $stream = [System.IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($file)
        try {
            $image = Wait-ImageOperation ($decoder::CreateAsync($stream)) $decoder
            $bitmap = Wait-ImageOperation ($image.GetSoftwareBitmapAsync()) $bitmapType
            try {
                $result = Wait-ImageOperation ($reader.RecognizeAsync($bitmap)) $resultType
                foreach ($line in $result.Lines) { $line.Text }
            } finally { $bitmap.Dispose() }
        } finally { $stream.Dispose() }
    } finally { $file.Dispose() }
}

$fixtures = @(
    @('contact-regions', $Regions, '096ccee255e3deb80bd9886c2fa384126e81408f6b5c76b8eb339a5a4fdf3e8c'),
    @('contact-sections', $Sections, '972ce48c76de5099e5fb443977670d9894deee36a2495132cc97dfb5881ebd30'),
    @('contact-similar', $Similar, '094ad6fc29631f799f13f648d8fcf59d86e076faeda8082805b6393e1c973d6d')
)
if ($French) {
    $fixtures += ,@('contact-fr', $French, '3f3e925f851531618e171a3564afbd8940ca6710f91c6cbd4a18a9a24a300d09')
}
function Test-UniqueLine([string[]]$Lines, [string]$Expected) {
    return @($Lines | Where-Object { [string]::Equals($_, $Expected, [StringComparison]::Ordinal) }).Count -eq 1
}
$truth = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $PSScriptRoot '../apps/web_app/tests/fictional-form-vision/contact-truth.json') | ConvertFrom-Json
$rows = foreach ($fixture in $fixtures) {
    $name, $path, $digest = $fixture
    $lines = @(Read-FictionalScreen $path $digest)
    $key = $truth.$name
    $headings = @($key.heading_checks.PSObject.Properties.Value)
    $values = @($key.applicant | ForEach-Object { $_[2] })
    [pscustomobject]@{
        fixture = $name
        sha256 = $digest
        headings = @($headings | Where-Object { Test-UniqueLine $lines $_ }).Count
        values = @($values | Where-Object { Test-UniqueLine $lines $_ }).Count
        lines = $lines
    }
}
[pscustomobject]@{language=$reader.RecognizerLanguage.LanguageTag; screens=$rows} | ConvertTo-Json -Depth 5
