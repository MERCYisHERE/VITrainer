param([Parameter(Mandatory=$true)][string]$Bundle)
$ErrorActionPreference='Stop'
Set-StrictMode -Version Latest
$installer=Join-Path $Bundle 'VITrainer-Setup.exe'
$fixture=Join-Path ([IO.Path]::GetTempPath()) ('VITrainer-components-test-'+[guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($fixture)
[IO.File]::WriteAllBytes((Join-Path $fixture 'vodka.exe'),[byte[]]@())
$oldSkip=$env:VITRAINER_SKIP_UPDATE;$oldMods=$env:VITRAINER_OPTIONAL_MODS;$oldAuto=$env:VITRAINER_AUTO_UPDATE
$env:VITRAINER_SKIP_UPDATE='1'
$env:VITRAINER_AUTO_UPDATE='0'
function Run([string]$Operation,[string]$Mods) {
    $env:VITRAINER_OPTIONAL_MODS=$Mods
    $p = Start-Process -FilePath $installer -ArgumentList $Operation, "`"$fixture`"" -Wait -PassThru
    if($p.ExitCode -ne 0){throw "$Operation $Mods failed ($($p.ExitCode))"}
}
function Present([string]$Rel,[bool]$Expected) {
    if ((Test-Path -LiteralPath (Join-Path $fixture $Rel)) -ne $Expected) {throw "Unexpected file state: $Rel expected=$Expected"}
}
function Mask2([int]$Expected) {
    $s=Get-Content -LiteralPath (Join-Path $fixture 'plugins/VITrainer-OptionalMods.ini') -Raw
    if($s -notmatch ("(?m)^mask2=$Expected\s*$")){throw "Unexpected mask2, expected $Expected ($s)"}
}
function Mask([int]$Expected) {
    $s=Get-Content -LiteralPath (Join-Path $fixture 'plugins/VITrainer-OptionalMods.ini') -Raw
    if($s -notmatch ("(?m)^mask=$Expected\s*$")){throw "Unexpected mask, expected $Expected ($s)"}
}
try {
    Run /install none
    Mask 0; Mask2 0; Present 'vise_core.dll' $true; Present 'plugins/vise-menu.asi' $true; Present 'plugins/fumee_drift.asi' $false
    Present 'Launch-VITrainer.cmd' $false; Present 'tools/VITrainer-Update.exe' $false
    Present 'plugins/vitrainer-bbc.asi' $true; Present 'plugins/NativeFirstPerson.asi' $false; Present 'plugins/ManualTransmission.asi' $false; Present 'mods/car_wardrobe.dll' $false; Present 'scripts/discord_rpc.luau' $false; Present 'plugins/lucia_emotes/poses/01_tease_sway.panim' $false; Present 'plugins/vi-emotes-pose.asi' $false
    $env:VITRAINER_AUTO_UPDATE='1'
    Run /install '15'; Mask 0; Mask2 2; Run /install '16'; Mask 0; Mask2 4
    Run /install '1,8,9,12'; Mask 2433
    Present 'Launch-VITrainer.cmd' $true; Present 'tools/VITrainer-Update.exe' $true
    $manifest=Get-Content -LiteralPath (Join-Path $fixture '.vitrainer-install-manifest.json') -Raw | ConvertFrom-Json
    if (!$manifest.auto_update -or $manifest.launch_target -ne 'vodka.exe') { throw 'Opt-in launch settings were not preserved' }
    Present 'mods/car_wardrobe.dll' $true; Present 'plugins/NativeFirstPerson.asi' $true; Present 'plugins/lucia_emotes/poses/01_tease_sway.panim' $true; Present 'plugins/ManualTransmission.asi' $false; Present 'scripts/discord_rpc.luau' $false
    # Custom removal of car wardrobe and Lucia Emotes retains Classic and Native First Person.
    Run /uninstall-mods '8,12'; Mask 257
    Present 'mods/car_wardrobe.dll' $false; Present 'plugins/lucia_emotes/poses/01_tease_sway.panim' $false; Present 'plugins/NativeFirstPerson.asi' $true; Present 'vise_core.dll' $true
    $env:VITRAINER_AUTO_UPDATE='0'
    Run /install all; Mask 8191; Mask2 7; Present 'plugins/fumee_drift.asi' $true; Present 'plugins/fumee_drift.ini' $true
    Present 'Launch-VITrainer.cmd' $false; Present 'tools/VITrainer-Update.exe' $false
    Present 'plugins/ManualTransmission.asi' $true; Present 'scripts/discord_rpc.luau' $true; Present 'plugins/vi-emotes-pose.asi' $true; Present 'mods/car_wardrobe.dll' $true
    Run /uninstall-mods all; Mask 0; Mask2 0; Present 'plugins/fumee_drift.asi' $false
    Present 'plugins/ManualTransmission.asi' $false; Present 'scripts/discord_rpc.luau' $false; Present 'plugins/vi-emotes-pose.asi' $false; Present 'mods/car_wardrobe.dll' $false; Present 'vise_core.dll' $true; Present 'plugins/vise-menu.asi' $true
    Run /uninstall none; Present 'vise_core.dll' $false; Present 'vodka.exe' $true
    Write-Host 'PASS: No, Custom, custom removal, Yes, all optional removal, complete uninstall.'
} finally {
    $env:VITRAINER_SKIP_UPDATE=$oldSkip;$env:VITRAINER_OPTIONAL_MODS=$oldMods;$env:VITRAINER_AUTO_UPDATE=$oldAuto
    $resolved=[IO.Path]::GetFullPath($fixture);$root=[IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd('\')+'\'
    if($resolved.StartsWith($root,[StringComparison]::OrdinalIgnoreCase) -and (Split-Path -Leaf $resolved) -match '^VITrainer-components-test-[0-9a-f]{32}$'){Remove-Item -LiteralPath $resolved -Recurse -Force}
}
