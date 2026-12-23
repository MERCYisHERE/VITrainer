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
$names = @('Get-PackageVersion','Get-LatestTrainerRelease','Expand-VerifiedTrainerZip','Invoke-InstallWithLatest','Read-LaunchSettings','Get-AutoUpdateOptIn','Resolve-LaunchTarget','Invoke-GameLaunch')
foreach ($function in $ast.FindAll({ param($node) $node -is [System.Management.Automation.Language.FunctionDefinitionAst] -and $node.Name -in $names }, $false)) {
    . ([scriptblock]::Create($function.Extent.Text))
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$ReleaseRepository = 'MERCYisHERE/VITrainer'
$temp = Join-Path ([IO.Path]::GetTempPath()) ('VITrainer-updater-test-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($temp)
$previousSkip = $env:VITRAINER_SKIP_UPDATE
$previousOpt = $env:VITRAINER_AUTO_UPDATE
$env:VITRAINER_AUTO_UPDATE = '1'
$MANIFEST_NAME = 'VITrainer-install-manifest.json'
$env:VITRAINER_SKIP_UPDATE = '0'
try {
    $BundleDir = Join-Path $temp 'local'; $target = Join-Path $temp 'runner'; $payload = Join-Path $temp 'payload'
    foreach ($dir in @($BundleDir,$target,$payload)) { [void][IO.Directory]::CreateDirectory($dir) }
    '{"trainer_version":"1.0.0","trainer_release_series":1}' | Set-Content -LiteralPath (Join-Path $BundleDir 'vise-bundle.json') -Encoding ASCII
    '{"trainer_version":"1.0.1","trainer_release_series":1}' | Set-Content -LiteralPath (Join-Path $payload 'vise-bundle.json') -Encoding ASCII
    '@echo off', 'if not "%VITRAINER_SKIP_UPDATE%"=="1" exit /b 33', 'exit /b 17' | Set-Content -LiteralPath (Join-Path $payload 'Install-VITrainer.cmd') -Encoding ASCII
    'test fixture' | Set-Content -LiteralPath (Join-Path $payload 'SHA256SUMS.txt') -Encoding ASCII
    $archiveName = 'VITrainer-v1.0.1-Windows-x64.zip'
    $archive = Join-Path $temp $archiveName
    [IO.Compression.ZipFile]::CreateFromDirectory($payload, $archive)
    $digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    $checksum = "$archive.sha256"
    "$digest  $archiveName" | Set-Content -LiteralPath $checksum -Encoding ASCII
    $assetBase = "https://github.com/$ReleaseRepository/releases/download/v1.0.1/"
    $script:metadata = [pscustomobject]@{draft=$false; prerelease=$false; tag_name='v1.0.1'; assets=@(
        [pscustomobject]@{name=$archiveName; browser_download_url=$assetBase+$archiveName; size=(Get-Item -LiteralPath $archive).Length;digest="sha256:$digest"},
        [pscustomobject]@{name="$archiveName.sha256"; browser_download_url=$assetBase+"$archiveName.sha256"; size=(Get-Item -LiteralPath $checksum).Length}
    )}
    $script:fixtureArchive = $archive
    $script:fixtureChecksum = $checksum
    $script:offline = $false
    $script:checks = 0
    $script:launches = 0
    $script:choice = 'N'
    $script:localCalls = 0
    function Invoke-RestMethod { param($Uri,$Headers,$TimeoutSec,$ErrorAction); $script:checks++; if($script:offline){throw 'fixture offline'}; return $script:metadata }
    function Invoke-WebRequest { param($Uri,[switch]$UseBasicParsing,$OutFile,$TimeoutSec,$ErrorAction); if($Uri.EndsWith('.sha256')){Copy-Item -LiteralPath $script:fixtureChecksum -Destination $OutFile}else{Copy-Item -LiteralPath $script:fixtureArchive -Destination $OutFile} }
    function Get-RunnerExesInDir { param($Dir); return @('vodka.exe') }
    function Read-PromptLine { param($Prompt); return $script:choice }
    function Start-Process { param($FilePath,$WorkingDirectory); if ($FilePath -ne (Join-Path $script:target 'vodka.exe')) { throw 'Unexpected launch target' }; $script:launches++ }
    function Test-BundleReady { return $true }
    function Wait-ForRunnerClosed { param($TargetDir,$Interactive); return $true }
    function Invoke-InstallCore { param($TargetDir,$RunnerExes,$Interactive); $script:localCalls++; return 0 }
    function Write-Info { param($Text) }
    function Write-Ok { param($Text) }
    function Write-Warn { param($Text); Write-Host "WARN: $Text" }
    function Write-Err { param($Text); Write-Host "ERROR: $Text" }
    $legacy = Join-Path $temp 'legacy'; [void][IO.Directory]::CreateDirectory($legacy)
    '{"trainer_version":"2.4.45"}' | Set-Content -LiteralPath (Join-Path $legacy 'vise-bundle.json') -Encoding ASCII
    if ((Get-PackageVersion $legacy) -ne [version]'0.0.0') { throw 'Legacy public-version migration failed' }
    $download = Get-LatestTrainerRelease
    if ($download.Version -ne [version]'1.0.1' -or $download.Name -ne $archiveName) { throw 'Release discovery failed' }
    $result = Invoke-InstallWithLatest -TargetDir $target -Interactive $false; if ($result -ne 17 -or $script:localCalls -ne 0) { throw "Download/delegate/exit-code test failed: result=$result localCalls=$script:localCalls" }
    ('0' * 64) + '  ' + $archiveName | Set-Content -LiteralPath $checksum -Encoding ASCII
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 1) { throw 'Checksum rejection/fallback failed' }
    $script:offline = $true
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 2) { throw 'Offline fallback failed' }
    '{"trainer_version":"1.0.2","trainer_release_series":1}' | Set-Content -LiteralPath (Join-Path $target 'vise-bundle.json') -Encoding ASCII
    $beforeDowngradeChecks = $script:checks
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 3 -or $script:checks -ne $beforeDowngradeChecks) { throw 'Offline manual downgrade failed' }
    $script:offline = $false
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false) -ne 0 -or $script:localCalls -ne 4 -or $script:checks -ne $beforeDowngradeChecks) { throw 'Online manual downgrade did not use the selected local package' }
    if ((Invoke-InstallWithLatest -TargetDir $target -Interactive $false -LaunchOnly $true) -ne 0 -or $script:localCalls -ne 4) { throw 'Launch updater tried to downgrade' }
    "$digest  $archiveName" | Set-Content -LiteralPath $checksum -Encoding ASCII
    '{"trainer_version":"1.0.0","trainer_release_series":1}' | Set-Content -LiteralPath (Join-Path $target 'vise-bundle.json') -Encoding ASCII
    [IO.File]::WriteAllText((Join-Path $target 'vodka.exe'),'fixture')
    [IO.File]::WriteAllText((Join-Path $target 'vodka-launcher.exe'),'fixture')
    if ((Resolve-LaunchTarget $target @('vodka.exe') $target) -ne 'vodka-launcher.exe') { throw 'Runner folder did not resolve to launcher' }
    if ((Resolve-LaunchTarget $target @('vodka.exe') ('"' + $target + '\' + '"')) -ne 'vodka-launcher.exe') { throw 'Quoted runner folder did not resolve' }
    if (Resolve-LaunchTarget $target @('vodka.exe') (Join-Path $target 'missing')) { throw 'Invalid requested launch path was accepted' }
    [IO.File]::Delete((Join-Path $target 'vodka-launcher.exe'))
    if ((Resolve-LaunchTarget $target @('vodka.exe') $target) -ne 'vodka.exe') { throw 'Runner executable fallback failed' }
    '{"auto_update":false,"launch_target":"vodka.exe"}' | Set-Content -LiteralPath (Join-Path $target $MANIFEST_NAME) -Encoding ASCII
    $baselineChecks = $script:checks
    if ((Invoke-GameLaunch $target) -ne 0 -or $script:checks -ne $baselineChecks -or $script:launches -ne 1) { throw 'Opt-out launch contacted GitHub or failed' }
    '{"auto_update":true,"launch_target":"vodka.exe"}' | Set-Content -LiteralPath (Join-Path $target $MANIFEST_NAME) -Encoding ASCII
    if ((Invoke-GameLaunch $target) -ne 0 -or $script:checks -ne ($baselineChecks+1) -or $script:launches -ne 2) { throw 'Declined launch update failed' }
    $script:choice='Y'
    if ((Invoke-GameLaunch $target) -ne 0 -or $script:checks -ne ($baselineChecks+2) -or $script:launches -ne 3) { throw 'Accepted launch update failed' }
    $script:metadata.tag_name='v2.4.45'
    if ($null -ne (Get-LatestTrainerRelease)) { throw 'Legacy release was not excluded' }
    $script:metadata.tag_name='v1.0.1'
    $unsafe = Join-Path $temp 'unsafe.zip'; $z = [IO.Compression.ZipFile]::Open($unsafe,[IO.Compression.ZipArchiveMode]::Create)
    try { [void]$z.CreateEntry('../escape.txt') } finally { $z.Dispose() }
    $blocked = $false
    try { Expand-VerifiedTrainerZip -Archive $unsafe -Destination (Join-Path $temp 'unsafe') } catch { $blocked = $true }
    if (!$blocked) { throw 'Path traversal was not rejected' }
    Write-Host 'PASS: release discovery, verified ZIP delegation, exit code, checksum rejection, offline fallback, manual downgrade, launch update protection, traversal rejection.'
} finally {
    $env:VITRAINER_SKIP_UPDATE = $previousSkip
    $env:VITRAINER_AUTO_UPDATE = $previousOpt
    $resolved = [IO.Path]::GetFullPath($temp)
    $root = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')+'\'
    if ($resolved.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolved) -match '^VITrainer-updater-test-[0-9a-f]{32}$') { Remove-Item -LiteralPath $resolved -Recurse -Force }
}
