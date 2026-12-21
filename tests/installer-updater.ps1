# Tests the embedded updater without touching any runner or downloading executable code.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$repo = Split-Path -Parent $PSScriptRoot
$source = [IO.File]::ReadAllText((Join-Path $repo 'Install-VITrainer.cmd'))
$marker = '#__VITRAINER_' + 'PS_START__'
$code = $source.Substring($source.IndexOf($marker) + $marker.Length)
$tokens = $null; $errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseInput($code, [ref]$tokens, [ref]$errors)
if ($errors.Count) { throw ($errors | Out-String) }
$names = @('Get-PackageVersion','Get-LatestTrainerRelease','Expand-VerifiedTrainerZip','Invoke-InstallWithLatest')
foreach ($function in $ast.FindAll({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in $names }, $false)) {
    . ([scriptblock]::Create($function.Extent.Text))
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$ReleaseRepository = 'MERCYisHERE/VITrainer'
$temp = Join-Path ([IO.Path]::GetTempPath()) ('VITrainer-updater-test-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($temp)
$previousSkip = $env:VITRAINER_SKIP_UPDATE
$env:VITRAINER_SKIP_UPDATE = '0'
try {
    $BundleDir = Join-Path $temp 'local'; $target = Join-Path $temp 'runner'; $payload = Join-Path $temp 'payload'
    foreach ($dir in @($BundleDir,$target,$payload)) { [void][IO.Directory]::CreateDirectory($dir) }
    '{"trainer_version":"2.4.44"}' | Set-Content -LiteralPath (Join-Path $BundleDir 'vise-bundle.json') -Encoding ASCII
    '{"trainer_version":"2.4.45"}' | Set-Content -LiteralPath (Join-Path $payload 'vise-bundle.json') -Encoding ASCII
    '@echo off', 'if not "%VITRAINER_SKIP_UPDATE%"=="1" exit /b 33', 'exit /b 17' | Set-Content -LiteralPath (Join-Path $payload 'Install-VITrainer.cmd') -Encoding ASCII
    'test fixture' | Set-Content -LiteralPath (Join-Path $payload 'SHA256SUMS.txt') -Encoding ASCII
    $archiveName = 'VITrainer-v2.4.45-Windows-x64.zip'
    $archive = Join-Path $temp $archiveName
    [IO.Compression.ZipFile]::CreateFromDirectory($payload, $archive)
    $digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $checksum = "$archive.sha256"
    "$digest  $archiveName" | Set-Content -LiteralPath $checksum -Encoding ASCII
    $assetBase = "https://github.com/$ReleaseRepository/releases/download/v2.4.45/"
    $script:metadata = [pscustomobject]@{draft=$false; prerelease=$false; tag_name='v2.4.45'; assets=@(
        [pscustomobject]@{name=$archiveName; browser_download_url=$assetBase+$archiveName; size=(Get-Item -LiteralPath $archive).Length;digest="sha256:$digest"},
        [pscustomobject]@{name="$archiveName.sha256"; browser_download_url=$assetBase+"$archiveName.sha256"; size=(Get-Item -LiteralPath $checksum).Length}
    )}
    $script:fixtureArchive = $archive
    $script:fixtureChecksum = $checksum
    $script:offline = $false
    $script:localCalls = 0
    function Invoke-RestMethod { param($Uri,$Headers,$TimeoutSec,$ErrorAction); if($script:offline){throw 'fixture offline'}; return $script:metadata }
    function Invoke-WebRequest { param($Uri,[switch]$UseBasicParsing,$OutFile,$TimeoutSec,$ErrorAction); if($Uri.EndsWith('.sha256')){Copy-Item -LiteralPath $script:fixtureChecksum -Destination $OutFile}else{Copy-Item -LiteralPath $script:fixtureArchive -Destination $OutFile} }
    function Test-BundleReady { return $true }
    function Wait-ForRunnerClosed { param($TargetDir,$Interactive); return $true }
    function Invoke-InstallCore { param($TargetDir,$RunnerExes,$Interactive); $script:localCalls++; return 0 }
    function Write-Info { param($Text) }
    function Write-Ok { param($Text) }
    function Write-Warn { param($Text); Write-Host "WARN: $Text" }
    function Write-Err { param($Text); Write-Host "ERROR: $Text" }
    $download = Get-LatestTrainerRelease
    if ($download.Version -ne [version]'2.4.45' -or $download.Name -ne $archiveName) { throw 'Release discovery failed' }
    $result = Invoke-InstallWithLatest -TargetDir $target -Interactive $false; if ($result -ne 17 -or $script:localCalls -ne 0) { throw "Download/delegate/exit-code test failed: result=$result localCalls=$script:localCalls" }
    ('0' * 64) + '  ' + $archiveName | Set-Content -LiteralPath $checksum -Encoding ASCII
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 1) { throw 'Checksum rejection/fallback failed' }
    $script:offline = $true
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 2) { throw 'Offline fallback failed' }
    '{"trainer_version":"2.4.46"}' | Set-Content -LiteralPath (Join-Path $target 'vise-bundle.json') -Encoding ASCII
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 1 -or $script:localCalls -ne 2) { throw 'Downgrade protection failed' }
    $unsafe = Join-Path $temp 'unsafe.zip'; $z = [IO.Compression.ZipFile]::Open($unsafe,[IO.Compression.ZipArchiveMode]::Create)
    try { [void]$z.CreateEntry('../escape.txt') } finally { $z.Dispose() }
    $blocked = $false
    try { Expand-VerifiedTrainerZip -Archive $unsafe -Destination (Join-Path $temp 'unsafe') } catch { $blocked = $true }
    if (!$blocked) { throw 'Path traversal was not rejected' }
    Write-Host 'PASS: release discovery, verified ZIP delegation, exit code, checksum rejection, offline fallback, downgrade protection, traversal rejection.'
} finally {
    $env:VITRAINER_SKIP_UPDATE = $previousSkip
    $resolved = [IO.Path]::GetFullPath($temp)
    $root = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')+'\'
    if ($resolved.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolved) -match '^VITrainer-updater-test-[0-9a-f]{32}$') { Remove-Item -LiteralPath $resolved -Recurse -Force }
}
