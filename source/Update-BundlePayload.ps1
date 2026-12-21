param(
    [Parameter(Mandatory = $true)][string]$Bundle,
    [Parameter(Mandatory = $true)][string]$BuildPath
)
$ErrorActionPreference = 'Stop'
$bundleDir = (Resolve-Path -LiteralPath $Bundle).Path
$sourceDir = Join-Path $bundleDir 'source'
$builtFiles = [ordered]@{
    'vise_core.dll' = Join-Path $BuildPath 'core/Release/vise_core.dll'
    'xinput1_4.dll' = Join-Path $BuildPath 'adapters/xinput1_4/Release/xinput1_4.dll'
    'ViceHook.dll' = Join-Path $BuildPath 'compat/Release/ViceHook.dll'
    'plugins/vise-luau.asi' = Join-Path $BuildPath 'plugins/luau/Release/vise-luau.asi'
    'plugins/vise-mnk.asi' = Join-Path $BuildPath 'plugins/vise-mnk/Release/vise-mnk.asi'
    'plugins/vise-vfs.asi' = Join-Path $BuildPath 'plugins/vise-vfs/Release/vise-vfs.asi'
    'plugins/vise-textures.asi' = Join-Path $BuildPath 'plugins/vise-textures/Release/vise-textures.asi'
    'plugins/vise-menu.asi' = Join-Path $sourceDir 'mods/examples/trainer/target/x86_64-pc-windows-msvc/release/vitrainer.dll'
    'plugins/NativeFirstPerson.asi' = Join-Path $sourceDir 'mods/native-first-person/target/release/NativeFirstPerson.dll'
    'plugins/ManualTransmission.asi' = Join-Path $sourceDir 'mods/manual-transmission/build/Release/ManualTransmission.asi'
    'plugins/vitrainer-bbc.asi' = Join-Path $sourceDir 'mods/vitrainer-bbc/target/release/vitrainer_bbc.dll'
    'tools/VI-Body-Preset-Installer.exe' = Join-Path $sourceDir 'mods/body-preset-installer/target/release/VI-Body-Preset-Installer.exe'
    'tools/VITrainer-Showroom.exe' = Join-Path $sourceDir 'target/x86_64-pc-windows-msvc/release/VITrainer-Showroom.exe'
    'mods/car_wardrobe.dll' = Join-Path $sourceDir 'mods/car-wardrobe/target/release/car_wardrobe.dll'
    'mods/vitrainer-bootstrap.dll' = Join-Path $BuildPath 'adapters/Release/vitrainer-bootstrap.dll'
}
foreach ($path in $builtFiles.Values) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Build output missing: $path" }
}
foreach ($entry in $builtFiles.GetEnumerator()) {
    Copy-Item -LiteralPath $entry.Value -Destination (Join-Path $bundleDir $entry.Key) -Force
}

$assets = @('xinput1_4.dll', 'vise_core.dll', 'ViceHook.dll', 'vise-bundle.json', 'vise.ini')
foreach ($dir in @('licenses', 'mods', 'plugins', 'profiles', 'scripts', 'sdk', 'tools')) {
    $folder = Join-Path $bundleDir $dir
    if (Test-Path -LiteralPath $folder -PathType Container) {
        $assets += Get-ChildItem -LiteralPath $folder -File -Recurse -Force |
            ForEach-Object { $_.FullName.Substring($bundleDir.Length + 1).Replace('\', '/') }
    }
}
$hashLines = foreach ($asset in ($assets | Sort-Object -Unique)) {
    $hash = (Get-FileHash -LiteralPath (Join-Path $bundleDir $asset) -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $asset"
}
[IO.File]::WriteAllLines((Join-Path $bundleDir 'SHA256SUMS.txt'), $hashLines, [Text.UTF8Encoding]::new($false))
